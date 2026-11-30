// SPDX-License-Identifier: GPL-3.0-or-later

//! Private keys for logging in: making them, reading the files other
//! programs write, and saying what a key is without showing it.

use russh::keys::ssh_key::LineEnding;
use russh::keys::{Algorithm, EcdsaCurve, HashAlg, PrivateKey};

use crate::SftpError;

/// The kinds of key that can be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// Ed25519: small, fast, and what to choose unless a site says otherwise.
    Ed25519,
    /// ECDSA on the NIST P-256 curve.
    EcdsaP256,
    /// ECDSA on the NIST P-384 curve.
    EcdsaP384,
    /// ECDSA on the NIST P-521 curve.
    EcdsaP521,
    /// RSA, for sites too old for anything else. Slow to make.
    Rsa,
}

impl KeyKind {
    /// Every kind, the recommended one first.
    pub const ALL: [Self; 5] = [
        Self::Ed25519,
        Self::EcdsaP256,
        Self::EcdsaP384,
        Self::EcdsaP521,
        Self::Rsa,
    ];

    /// What the kind is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ed25519 => "Ed25519",
            Self::EcdsaP256 => "ECDSA P-256",
            Self::EcdsaP384 => "ECDSA P-384",
            Self::EcdsaP521 => "ECDSA P-521",
            Self::Rsa => "RSA",
        }
    }
}

/// What can be said about a key without showing the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInfo {
    /// The algorithm, such as `ssh-ed25519`.
    pub algorithm: String,
    /// SHA-256 of the public half, as OpenSSH prints it.
    pub fingerprint: String,
    /// The public half as a line for a server's `authorized_keys`.
    pub public: String,
}

fn unusable(error: impl std::fmt::Display) -> SftpError {
    SftpError::Key(error.to_string())
}

/// Makes a new private key, returned as the text of an OpenSSH key file
/// that is not locked: it is for the vault, which is.
pub fn generate(kind: KeyKind, comment: &str) -> Result<String, SftpError> {
    let algorithm = match kind {
        KeyKind::Ed25519 => Algorithm::Ed25519,
        KeyKind::EcdsaP256 => Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP256,
        },
        KeyKind::EcdsaP384 => Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP384,
        },
        KeyKind::EcdsaP521 => Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP521,
        },
        KeyKind::Rsa => Algorithm::Rsa { hash: None },
    };
    let mut key = PrivateKey::random(&mut rand::rng(), algorithm).map_err(unusable)?;
    key.set_comment(comment);
    Ok(key
        .to_openssh(LineEnding::LF)
        .map_err(unusable)?
        .to_string())
}

/// Reads a private key written by OpenSSH, `PuTTY` or in PKCS#8 form,
/// unlocking it if it is locked, and returns it as the text of an OpenSSH
/// key file that is not locked.
pub fn import(text: &str, passphrase: Option<&str>) -> Result<String, SftpError> {
    let passphrase = passphrase.filter(|passphrase| !passphrase.is_empty());
    let key = russh::keys::decode_secret_key(text, passphrase).map_err(unusable)?;
    Ok(key
        .to_openssh(LineEnding::LF)
        .map_err(unusable)?
        .to_string())
}

/// Says what an unlocked key is.
pub fn describe(private: &str) -> Result<KeyInfo, SftpError> {
    let key = PrivateKey::from_openssh(private).map_err(unusable)?;
    let public = key.public_key();
    Ok(KeyInfo {
        algorithm: public.algorithm().as_str().to_owned(),
        fingerprint: public.fingerprint(HashAlg::Sha256).to_string(),
        public: public.to_openssh().map_err(unusable)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_key_of_every_quick_kind_is_usable_and_says_what_it_is() {
        for (kind, algorithm) in [
            (KeyKind::Ed25519, "ssh-ed25519"),
            (KeyKind::EcdsaP256, "ecdsa-sha2-nistp256"),
            (KeyKind::EcdsaP384, "ecdsa-sha2-nistp384"),
            (KeyKind::EcdsaP521, "ecdsa-sha2-nistp521"),
        ] {
            let private = generate(kind, "made for a test").unwrap();
            assert!(
                private.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"),
                "{kind:?}"
            );
            let info = describe(&private).unwrap();
            assert_eq!(info.algorithm, algorithm);
            assert!(
                info.fingerprint.starts_with("SHA256:"),
                "{}",
                info.fingerprint
            );
            assert!(
                info.public.starts_with(algorithm) && info.public.ends_with(" made for a test"),
                "{}",
                info.public
            );
            assert!(!info.public.contains("PRIVATE"));
            // The same key read back is the same key.
            let read_back = import(&private, None).unwrap();
            assert_eq!(describe(&read_back).unwrap(), info);
            // Two keys are never the same.
            let other = describe(&generate(kind, "").unwrap()).unwrap();
            assert_ne!(other.fingerprint, describe(&private).unwrap().fingerprint);
        }
        assert_eq!(KeyKind::ALL.len(), 5);
        assert_eq!(
            KeyKind::ALL[0].name(),
            "Ed25519",
            "the recommended kind first"
        );
    }

    #[test]
    fn a_locked_key_is_unlocked_on_the_way_in() {
        let private = generate(KeyKind::Ed25519, "locked").unwrap();
        let locked = PrivateKey::from_openssh(&private)
            .unwrap()
            .encrypt(&mut rand::rng(), "open sesame")
            .unwrap()
            .to_openssh(LineEnding::LF)
            .unwrap()
            .to_string();
        assert_ne!(locked, private);
        assert!(
            describe(&locked).is_ok(),
            "what it is can be said without unlocking it"
        );

        let unlocked = import(&locked, Some("open sesame")).unwrap();
        assert_eq!(describe(&unlocked).unwrap(), describe(&private).unwrap());
        assert!(
            !PrivateKey::from_openssh(&unlocked).unwrap().is_encrypted(),
            "what goes to the vault is not locked a second time"
        );
        for passphrase in [None, Some(""), Some("wrong")] {
            let error = import(&locked, passphrase).unwrap_err();
            assert!(
                matches!(error, SftpError::Key(_)),
                "{passphrase:?}: {error}"
            );
        }
        // A passphrase given for a key that has none does no harm.
        assert!(import(&private, Some("unneeded")).is_ok());
    }

    #[test]
    fn what_is_not_a_key_is_refused_without_repeating_it() {
        for text in [
            "",
            "not a key",
            "-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n-----END OPENSSH PRIVATE KEY-----\n",
        ] {
            let error = import(text, None).unwrap_err();
            assert!(matches!(error, SftpError::Key(_)), "{error}");
            assert!(describe(text).is_err());
        }
    }
}
