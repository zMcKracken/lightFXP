// SPDX-License-Identifier: GPL-3.0-or-later

//! The vault: passwords and keys, encrypted under a master password.
//!
//! The site list is a readable text file and holds no secrets. Every secret
//! lives here, under a name such as `site/<id>/password`.
//!
//! # File format
//!
//! ```text
//! offset  size  content
//!      0     8  magic: "LFXPVLT" followed by the format version, 1
//!      8     4  Argon2id memory cost in KiB, little endian
//!     12     4  Argon2id time cost (passes), little endian
//!     16     4  Argon2id parallelism (lanes), little endian
//!     20    16  salt
//!     36    24  nonce
//!     60     n  XChaCha20-Poly1305 ciphertext and tag; the 60 bytes above are
//!               the associated data, so tampering with them is detected
//! ```
//!
//! The key is Argon2id(master password, salt). The plaintext is a count
//! followed by that many name/value pairs, each a length-prefixed byte string
//! (lengths are 32-bit little endian), sorted by name. A fresh nonce is drawn
//! every time the vault is written.

use std::collections::BTreeMap;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305};
use zeroize::Zeroizing;

const MAGIC: &[u8; 8] = b"LFXPVLT\x01";
const SALT_LENGTH: usize = 16;
const NONCE_LENGTH: usize = 24;
const HEADER_LENGTH: usize = 8 + 12 + SALT_LENGTH + NONCE_LENGTH;
const KEY_LENGTH: usize = 32;

/// How hard the key derivation is. Stored in the file, so it can be raised
/// later without breaking old vaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParameters {
    /// Memory in KiB.
    pub memory_kib: u32,
    /// Passes over the memory.
    pub passes: u32,
    /// Lanes.
    pub lanes: u32,
}

impl KdfParameters {
    /// What new vaults use: 64 MiB, three passes, one lane. Unlocking takes
    /// a fraction of a second; guessing a password takes that for every try.
    pub const STANDARD: Self = Self {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: 1,
    };

    /// The most a file may ask for. A hostile file must not be able to make
    /// the application allocate gigabytes or spin for minutes.
    const LIMIT: Self = Self {
        memory_kib: 1024 * 1024,
        passes: 16,
        lanes: 16,
    };

    fn is_acceptable(self) -> bool {
        (8..=Self::LIMIT.memory_kib).contains(&self.memory_kib)
            && (1..=Self::LIMIT.passes).contains(&self.passes)
            && (1..=Self::LIMIT.lanes).contains(&self.lanes)
    }
}

/// Why a vault could not be opened or written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VaultError {
    /// The master password is wrong, or the file was modified. The two cannot
    /// be told apart, by design.
    #[error("wrong master password, or the vault file has been altered")]
    WrongPasswordOrAltered,
    /// The file is not a vault, is truncated, or asks for unreasonable parameters.
    #[error("the vault file is not valid: {0}")]
    Invalid(&'static str),
    /// The file was written by a newer version of the application.
    #[error("the vault file uses format version {0}, which this version cannot read")]
    UnsupportedVersion(u8),
    /// The key could not be derived or the system gave no random bytes.
    #[error("cannot protect the vault: {0}")]
    Crypto(String),
}

/// An unlocked vault.
pub struct Vault {
    entries: BTreeMap<String, Zeroizing<String>>,
    key: Zeroizing<[u8; KEY_LENGTH]>,
    salt: [u8; SALT_LENGTH],
    parameters: KdfParameters,
}

impl Vault {
    /// A new, empty vault protected by `password`.
    pub fn create(password: &str) -> Result<Self, VaultError> {
        Self::create_with(password, KdfParameters::STANDARD)
    }

    /// A new, empty vault with specific key-derivation parameters.
    pub fn create_with(password: &str, parameters: KdfParameters) -> Result<Self, VaultError> {
        let mut salt = [0u8; SALT_LENGTH];
        random(&mut salt)?;
        let key = derive(password, &salt, parameters)?;
        Ok(Self {
            entries: BTreeMap::new(),
            key,
            salt,
            parameters,
        })
    }

    /// Opens the contents of a vault file with the master password.
    pub fn open(file: &[u8], password: &str) -> Result<Self, VaultError> {
        let (header, ciphertext) = file
            .split_at_checked(HEADER_LENGTH)
            .ok_or(VaultError::Invalid("too short"))?;
        let (magic, rest) = header.split_at(MAGIC.len());
        match (magic.get(..7), magic.get(7)) {
            (Some(name), Some(&version)) if name == MAGIC.get(..7).unwrap_or(&[]) => {
                if version != 1 {
                    return Err(VaultError::UnsupportedVersion(version));
                }
            }
            _ => return Err(VaultError::Invalid("not a vault file")),
        }

        let number = |offset: usize| {
            rest.get(offset..offset + 4)
                .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
                .map(u32::from_le_bytes)
                .ok_or(VaultError::Invalid("truncated header"))
        };
        let parameters = KdfParameters {
            memory_kib: number(0)?,
            passes: number(4)?,
            lanes: number(8)?,
        };
        if !parameters.is_acceptable() {
            return Err(VaultError::Invalid(
                "unreasonable key-derivation parameters",
            ));
        }
        let salt: [u8; SALT_LENGTH] = rest
            .get(12..12 + SALT_LENGTH)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(VaultError::Invalid("truncated header"))?;
        let nonce = rest
            .get(12 + SALT_LENGTH..)
            .ok_or(VaultError::Invalid("truncated header"))?;
        let nonce: [u8; NONCE_LENGTH] = nonce
            .try_into()
            .map_err(|_| VaultError::Invalid("truncated header"))?;

        let key = derive(password, &salt, parameters)?;
        let cipher = XChaCha20Poly1305::new((&*key).into());
        let plaintext = cipher
            .decrypt(
                (&nonce).into(),
                Payload {
                    msg: ciphertext,
                    aad: header,
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| VaultError::WrongPasswordOrAltered)?;

        Ok(Self {
            entries: decode(&plaintext)?,
            key,
            salt,
            parameters,
        })
    }

    /// The bytes to write to the vault file. A new nonce is used every time.
    pub fn seal(&self) -> Result<Vec<u8>, VaultError> {
        let mut nonce = [0u8; NONCE_LENGTH];
        random(&mut nonce)?;
        self.seal_with(&nonce)
    }

    fn seal_with(&self, nonce: &[u8; NONCE_LENGTH]) -> Result<Vec<u8>, VaultError> {
        let mut file = Vec::with_capacity(HEADER_LENGTH + 256);
        file.extend_from_slice(MAGIC);
        file.extend_from_slice(&self.parameters.memory_kib.to_le_bytes());
        file.extend_from_slice(&self.parameters.passes.to_le_bytes());
        file.extend_from_slice(&self.parameters.lanes.to_le_bytes());
        file.extend_from_slice(&self.salt);
        file.extend_from_slice(nonce);

        let plaintext = Zeroizing::new(encode(&self.entries)?);
        let cipher = XChaCha20Poly1305::new((&*self.key).into());
        let ciphertext = cipher
            .encrypt(
                nonce.into(),
                Payload {
                    msg: &plaintext,
                    aad: &file,
                },
            )
            .map_err(|_| VaultError::Crypto("encryption failed".to_owned()))?;
        file.extend_from_slice(&ciphertext);
        Ok(file)
    }

    /// The secret stored under `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries.get(name).map(|secret| secret.as_str())
    }

    /// Stores a secret, replacing any previous one of that name.
    pub fn set(&mut self, name: &str, secret: &str) {
        self.entries
            .insert(name.to_owned(), Zeroizing::new(secret.to_owned()));
    }

    /// Forgets a secret. Returns whether there was one.
    pub fn remove(&mut self, name: &str) -> bool {
        self.entries.remove(name).is_some()
    }

    /// Forgets every secret whose name starts with `prefix`, such as all
    /// those of a deleted site. Returns how many there were.
    pub fn remove_prefix(&mut self, prefix: &str) -> usize {
        let before = self.entries.len();
        self.entries.retain(|name, _| !name.starts_with(prefix));
        before - self.entries.len()
    }

    /// Copies every secret whose name starts with `from` to the same name
    /// under `to`, as when a site is duplicated.
    pub fn copy_prefix(&mut self, from: &str, to: &str) {
        let copies: Vec<(String, Zeroizing<String>)> = self
            .entries
            .iter()
            .filter_map(|(name, secret)| {
                Some((format!("{to}{}", name.strip_prefix(from)?), secret.clone()))
            })
            .collect();
        self.entries.extend(copies);
    }

    /// The names of the stored secrets, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Protects the vault with a new master password. Takes effect in the
    /// file the next time it is written.
    pub fn change_password(&mut self, password: &str) -> Result<(), VaultError> {
        let mut salt = [0u8; SALT_LENGTH];
        random(&mut salt)?;
        self.key = derive(password, &salt, self.parameters)?;
        self.salt = salt;
        Ok(())
    }
}

// Printing a vault must never print what it holds.
impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

fn random(buffer: &mut [u8]) -> Result<(), VaultError> {
    getrandom::fill(buffer).map_err(|error| VaultError::Crypto(format!("no random bytes: {error}")))
}

fn derive(
    password: &str,
    salt: &[u8; SALT_LENGTH],
    parameters: KdfParameters,
) -> Result<Zeroizing<[u8; KEY_LENGTH]>, VaultError> {
    let crypto = |error: argon2::Error| VaultError::Crypto(error.to_string());
    let params = Params::new(
        parameters.memory_kib,
        parameters.passes,
        parameters.lanes,
        Some(KEY_LENGTH),
    )
    .map_err(crypto)?;
    let mut key = Zeroizing::new([0u8; KEY_LENGTH]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, key.as_mut_slice())
        .map_err(crypto)?;
    Ok(key)
}

fn encode(entries: &BTreeMap<String, Zeroizing<String>>) -> Result<Vec<u8>, VaultError> {
    let length = |bytes: &[u8]| {
        u32::try_from(bytes.len()).map_err(|_| VaultError::Invalid("a secret is too large"))
    };
    let mut plaintext = Vec::new();
    plaintext.extend_from_slice(&length_of_map(entries)?.to_le_bytes());
    for (name, secret) in entries {
        plaintext.extend_from_slice(&length(name.as_bytes())?.to_le_bytes());
        plaintext.extend_from_slice(name.as_bytes());
        plaintext.extend_from_slice(&length(secret.as_bytes())?.to_le_bytes());
        plaintext.extend_from_slice(secret.as_bytes());
    }
    Ok(plaintext)
}

fn length_of_map(entries: &BTreeMap<String, Zeroizing<String>>) -> Result<u32, VaultError> {
    u32::try_from(entries.len()).map_err(|_| VaultError::Invalid("too many secrets"))
}

fn decode(mut plaintext: &[u8]) -> Result<BTreeMap<String, Zeroizing<String>>, VaultError> {
    const BROKEN: VaultError = VaultError::Invalid("malformed contents");
    fn take<'a>(input: &mut &'a [u8], count: usize) -> Result<&'a [u8], VaultError> {
        let (head, tail) = input.split_at_checked(count).ok_or(BROKEN)?;
        *input = tail;
        Ok(head)
    }
    fn number(input: &mut &[u8]) -> Result<usize, VaultError> {
        let bytes: [u8; 4] = take(input, 4)?.try_into().map_err(|_| BROKEN)?;
        usize::try_from(u32::from_le_bytes(bytes)).map_err(|_| BROKEN)
    }
    fn text(input: &mut &[u8]) -> Result<String, VaultError> {
        let length = number(input)?;
        String::from_utf8(take(input, length)?.to_vec()).map_err(|_| BROKEN)
    }

    let count = number(&mut plaintext)?;
    let mut entries = BTreeMap::new();
    for _ in 0..count {
        let name = text(&mut plaintext)?;
        let secret = Zeroizing::new(text(&mut plaintext)?);
        entries.insert(name, secret);
    }
    if plaintext.is_empty() {
        Ok(entries)
    } else {
        Err(BROKEN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small parameters so the tests are quick.
    const QUICK: KdfParameters = KdfParameters {
        memory_kib: 8192,
        passes: 2,
        lanes: 1,
    };

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
            .collect()
    }

    /// A vault produced outside this code base: the key by `openssl kdf
    /// ARGON2ID`, the encryption by a separate pure-Python XChaCha20-Poly1305
    /// that reproduces the vectors of draft-irtf-cfrg-xchacha-03.
    /// Password `correct-horse`, salt 00..0f, nonce 40..57.
    const INDEPENDENT_VAULT: &str = "4c465850564c5401002000000200000001000000000102030405060708090a0b0c0d0e0f\
        404142434445464748494a4b4c4d4e4f505152535455565783a63df50bd9b01914da81204de2c08fd1860bc9f16bd5e3cbc104a4\
        2f1766687d3d3914c7b1d2af331a96ceca678935d05de6e239ca08c8387d84fb5ae885f816dbcdf94d05688fd8e13eae92a44562\
        b27623b69f";

    #[test]
    fn key_derivation_matches_openssl() {
        let salt: [u8; 16] = core::array::from_fn(|index| u8::try_from(index).unwrap());
        let key = derive("correct-horse", &salt, QUICK).unwrap();
        assert_eq!(
            key.as_slice(),
            hex("8245ad62c32c439323a98cb9508a3ce03aaa1f18a4e2f0904ac1f39207db2769")
        );
    }

    #[test]
    fn a_vault_written_elsewhere_opens() {
        let vault = Vault::open(&hex(INDEPENDENT_VAULT), "correct-horse").unwrap();
        assert_eq!(
            vault.names().collect::<Vec<_>>(),
            ["proxy/office", "site/abc/password"]
        );
        assert_eq!(vault.get("site/abc/password"), Some("s3cret-\u{3c0}"));
        assert_eq!(vault.get("proxy/office"), Some("another one"));
    }

    #[test]
    fn sealing_with_the_same_nonce_reproduces_that_file_exactly() {
        let vault = Vault::open(&hex(INDEPENDENT_VAULT), "correct-horse").unwrap();
        let nonce: [u8; 24] = core::array::from_fn(|index| 0x40 + u8::try_from(index).unwrap());
        assert_eq!(vault.seal_with(&nonce).unwrap(), hex(INDEPENDENT_VAULT));
    }

    #[test]
    fn round_trip() {
        let mut vault = Vault::create_with("master", QUICK).unwrap();
        vault.set("site/1/password", "hunter2");
        vault.set(
            "site/2/key",
            "-----BEGIN OPENSSH PRIVATE KEY-----\nmulti\nline\n-----END OPENSSH PRIVATE KEY-----\n",
        );
        vault.set("empty", "");
        let file = vault.seal().unwrap();

        let opened = Vault::open(&file, "master").unwrap();
        assert_eq!(opened.get("site/1/password"), Some("hunter2"));
        assert!(opened.get("site/2/key").unwrap().contains("multi\nline"));
        assert_eq!(opened.get("empty"), Some(""));
        assert_eq!(opened.get("missing"), None);
        assert_eq!(opened.names().count(), 3);
    }

    #[test]
    fn the_wrong_password_is_refused() {
        let mut vault = Vault::create_with("right", QUICK).unwrap();
        vault.set("a", "b");
        let file = vault.seal().unwrap();
        assert_eq!(
            Vault::open(&file, "wrong").unwrap_err(),
            VaultError::WrongPasswordOrAltered
        );
        assert_eq!(
            Vault::open(&file, "").unwrap_err(),
            VaultError::WrongPasswordOrAltered
        );
        assert_eq!(
            Vault::open(&file, "Right").unwrap_err(),
            VaultError::WrongPasswordOrAltered
        );
    }

    #[test]
    fn any_altered_byte_is_detected() {
        let mut vault = Vault::create_with("master", QUICK).unwrap();
        vault.set("site/1/password", "hunter2");
        let file = vault.seal().unwrap();
        // Header (parameters, salt, nonce) and ciphertext alike.
        for index in [20, 30, 36, 59, 60, file.len() - 17, file.len() - 1] {
            let mut altered = file.clone();
            altered[index] ^= 0x01;
            assert_eq!(
                Vault::open(&altered, "master").unwrap_err(),
                VaultError::WrongPasswordOrAltered,
                "byte {index}"
            );
        }
        let mut truncated = file.clone();
        truncated.pop();
        assert_eq!(
            Vault::open(&truncated, "master").unwrap_err(),
            VaultError::WrongPasswordOrAltered
        );
    }

    #[test]
    fn every_write_uses_a_fresh_nonce() {
        let mut vault = Vault::create_with("master", QUICK).unwrap();
        vault.set("a", "b");
        let (first, second) = (vault.seal().unwrap(), vault.seal().unwrap());
        assert_ne!(first, second);
        assert_eq!(first.len(), second.len());
        assert_eq!(first[..36], second[..36], "same parameters and salt");
        assert_ne!(first[36..60], second[36..60], "different nonce");
    }

    #[test]
    fn secrets_do_not_appear_in_the_file_or_in_debug_output() {
        let mut vault = Vault::create_with("master", QUICK).unwrap();
        vault.set("site/visible-name", "hunter2-very-secret");
        let file = vault.seal().unwrap();
        let contains = |needle: &[u8]| file.windows(needle.len()).any(|window| window == needle);
        assert!(!contains(b"hunter2-very-secret"));
        assert!(!contains(b"site/visible-name"), "names are encrypted too");
        assert!(!format!("{vault:?}").contains("hunter2"));
    }

    #[test]
    fn changing_the_password() {
        let mut vault = Vault::create_with("old", QUICK).unwrap();
        vault.set("a", "b");
        vault.change_password("new").unwrap();
        let file = vault.seal().unwrap();
        assert_eq!(
            Vault::open(&file, "old").unwrap_err(),
            VaultError::WrongPasswordOrAltered
        );
        assert_eq!(Vault::open(&file, "new").unwrap().get("a"), Some("b"));
    }

    #[test]
    fn removing_and_replacing() {
        let mut vault = Vault::create_with("master", QUICK).unwrap();
        vault.set("a", "one");
        vault.set("a", "two");
        assert_eq!(vault.get("a"), Some("two"));
        assert!(vault.remove("a"));
        assert!(!vault.remove("a"));
        assert_eq!(vault.names().count(), 0);
        // An empty vault round-trips too.
        assert_eq!(
            Vault::open(&vault.seal().unwrap(), "master")
                .unwrap()
                .names()
                .count(),
            0
        );
    }

    #[test]
    fn secrets_of_a_site_are_removed_and_copied_together() {
        let mut vault = Vault::create_with("master", QUICK).unwrap();
        vault.set("site/a/password", "one");
        vault.set("site/a/key-passphrase", "two");
        vault.set("site/ab/password", "three");
        vault.copy_prefix("site/a/", "site/c/");
        assert_eq!(vault.get("site/c/password"), Some("one"));
        assert_eq!(vault.get("site/c/key-passphrase"), Some("two"));
        assert_eq!(vault.names().count(), 5);
        assert_eq!(vault.remove_prefix("site/a/"), 2);
        assert_eq!(
            vault.get("site/ab/password"),
            Some("three"),
            "a longer identifier is another site"
        );
        assert_eq!(vault.remove_prefix("site/a/"), 0);
    }

    #[test]
    fn files_that_are_not_vaults() {
        assert_eq!(
            Vault::open(b"", "x").unwrap_err(),
            VaultError::Invalid("too short")
        );
        assert_eq!(
            Vault::open(&[0u8; 59], "x").unwrap_err(),
            VaultError::Invalid("too short")
        );
        assert_eq!(
            Vault::open(&[0u8; 200], "x").unwrap_err(),
            VaultError::Invalid("not a vault file")
        );

        let mut newer = hex(INDEPENDENT_VAULT);
        newer[7] = 2;
        assert_eq!(
            Vault::open(&newer, "correct-horse").unwrap_err(),
            VaultError::UnsupportedVersion(2)
        );
    }

    #[test]
    fn hostile_parameters_are_refused_before_any_work_is_done() {
        let base = hex(INDEPENDENT_VAULT);
        let with = |offset: usize, value: u32| {
            let mut file = base.clone();
            file[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            Vault::open(&file, "correct-horse").unwrap_err()
        };
        let refused = VaultError::Invalid("unreasonable key-derivation parameters");
        assert_eq!(with(8, u32::MAX), refused, "4 TiB of memory");
        assert_eq!(with(8, 0), refused);
        assert_eq!(with(12, 1_000_000), refused, "a million passes");
        assert_eq!(with(12, 0), refused);
        assert_eq!(with(16, 0), refused);
        assert_eq!(with(16, 10_000), refused);
    }

    #[test]
    fn standard_parameters_work() {
        let mut vault = Vault::create("master").unwrap();
        vault.set("a", "b");
        assert_eq!(
            Vault::open(&vault.seal().unwrap(), "master")
                .unwrap()
                .get("a"),
            Some("b")
        );
    }
}
