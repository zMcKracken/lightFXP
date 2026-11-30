// SPDX-License-Identifier: GPL-3.0-or-later

//! SFTP sessions over SSH.
//!
//! An [`SftpSession`] is to an SFTP site what `lightfxp_ftp::Session` is to
//! an FTP one: connect, prove who we are, list, transfer with resume,
//! rename, delete. There is no site-to-site transfer in SFTP: the engine
//! relays such transfers through this computer.
//!
//! # Host keys
//!
//! The first time a site is connected to, its host key is unknown and the
//! connection is refused with [`SftpError::UnknownHostKey`], which carries
//! the key's fingerprint so that a person can be asked. Once accepted, the
//! fingerprint is kept with the site. If the site later presents another
//! key, the connection is refused with [`SftpError::ChangedHostKey`]: that
//! is what an attacker in the middle looks like, and it is never accepted
//! silently.

pub mod keys;

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lightfxp_net::proxy::{self, ProxyError, Tunnel};
use lightfxp_proto::{Entry, EntryKind, ListingTime};
use russh::client::{self, AuthResult, Handle, KeyboardInteractiveAuthResponse};
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::{HashAlg, PrivateKeyWithHashAlg};
use russh_sftp::client::SftpSession as Subsystem;
use russh_sftp::protocol::{FileAttributes, FileType, OpenFlags};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};

/// How to prove who we are.
#[derive(Clone)]
pub enum Login {
    /// FlashFXP "Normal" and "Prompt for password".
    Password(String),
    /// FlashFXP "Public Key": a private key in OpenSSH format. If the key is
    /// refused and a password is given, the password is tried, as FlashFXP does.
    Key {
        /// The text of the key file.
        key: String,
        /// What unlocks the key, if it is encrypted.
        passphrase: Option<String>,
        /// A password to fall back on.
        password: Option<String>,
    },
    /// FlashFXP "Public Key (Pageant)": a key held by the SSH agent: Pageant
    /// or OpenSSH's agent on Windows, `SSH_AUTH_SOCK` elsewhere.
    Agent {
        /// Where the agent listens, when it is not where the system says.
        socket: Option<PathBuf>,
    },
}

// Secrets must not end up in a log or an error message.
impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Password(_) => "Login::Password(****)",
            Self::Key { .. } => "Login::Key(****)",
            Self::Agent { .. } => "Login::Agent",
        })
    }
}

/// The options of an SFTP session.
#[derive(Debug, Clone)]
pub struct SftpOptions {
    /// Time allowed for the connection and for each step of the login.
    pub connect_timeout: Duration,
    /// Longest pause tolerated in the middle of a transfer.
    pub idle_timeout: Duration,
    /// FlashFXP "Enable Compression": SSH's own zlib.
    pub compression: bool,
    /// FlashFXP "SFTP Encryption: Ciphers": the ones offered, in order.
    /// Empty for the library's own choice. Names not known are left out.
    pub ciphers: Vec<String>,
    /// The same for MACs.
    pub macs: Vec<String>,
    /// A proxy the connection goes through.
    pub proxy: Option<Tunnel>,
    /// Send an SSH keep-alive this often while idle.
    pub keepalive: Option<Duration>,
    /// FlashFXP "Bind Socket to IP": the local address connections leave from.
    pub bind_address: Option<IpAddr>,
    /// FlashFXP "TCP/IP Buffer Size: Send"; `None` leaves it to the system.
    pub send_buffer: Option<u32>,
    /// FlashFXP "TCP/IP Buffer Size: Receive".
    pub receive_buffer: Option<u32>,
    /// FlashFXP's custom SFTP server: a program started on the site in
    /// place of its `sftp` subsystem. Empty for the subsystem.
    pub server: String,
}

impl Default for SftpOptions {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(60),
            compression: false,
            ciphers: Vec::new(),
            macs: Vec::new(),
            proxy: None,
            keepalive: None,
            bind_address: None,
            send_buffer: None,
            receive_buffer: None,
            server: String::new(),
        }
    }
}

/// Why something went wrong.
#[derive(Debug, thiserror::Error)]
pub enum SftpError {
    /// The network failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Something took too long.
    #[error("timed out after {after:?} while {doing}")]
    Timeout {
        /// What was being done.
        doing: &'static str,
        /// The limit.
        after: Duration,
    },
    /// The site's host key has not been seen before.
    #[error("the host key of this site is not known yet: {algorithm} {fingerprint}")]
    UnknownHostKey {
        /// The key's algorithm, such as `ssh-ed25519`.
        algorithm: String,
        /// SHA-256 of the key, as OpenSSH prints it.
        fingerprint: String,
    },
    /// The site presents another host key than the one accepted before.
    #[error(
        "THE HOST KEY OF THIS SITE HAS CHANGED: it is now {algorithm} {fingerprint}. \
         Someone may be intercepting the connection"
    )]
    ChangedHostKey {
        /// The algorithm of the key presented now.
        algorithm: String,
        /// Its fingerprint.
        fingerprint: String,
    },
    /// The site did not accept who we say we are.
    #[error("the site refused the login: {0}")]
    Authentication(String),
    /// The private key cannot be used.
    #[error("the private key cannot be used: {0}")]
    Key(String),
    /// The SSH connection failed.
    #[error("SSH: {0}")]
    Ssh(String),
    /// The site refused an operation on a file.
    #[error("{0}")]
    Refused(String),
    /// The proxy did not give us the connection.
    #[error(transparent)]
    Proxy(#[from] ProxyError),
    /// What the data was being read from, or written to, on this side
    /// failed: a file of this computer, usually.
    #[error("{0}")]
    Local(std::io::Error),
}

impl SftpError {
    /// Whether another attempt could end differently: the network, as
    /// opposed to the site's considered answer.
    #[must_use]
    pub const fn is_transient(&self) -> bool {
        matches!(self, Self::Io(_) | Self::Timeout { .. } | Self::Ssh(_))
    }

    /// Whether the connection is of no use after this: the network failed,
    /// as opposed to the site saying no.
    #[must_use]
    pub const fn breaks_connection(&self) -> bool {
        matches!(self, Self::Io(_) | Self::Timeout { .. } | Self::Ssh(_))
    }
}

/// What a host key is known by: its algorithm and its SHA-256 fingerprint,
/// separated by a space, as kept with the site.
#[must_use]
pub fn host_key_entry(algorithm: &str, fingerprint: &str) -> String {
    format!("{algorithm} {fingerprint}")
}

/// What the key presented by a site means, given the keys accepted for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKeyVerdict {
    /// One of the accepted keys.
    Accepted,
    /// No key has been accepted for this site yet.
    Unknown,
    /// Keys have been accepted, and this is not one of them.
    Changed,
}

/// Judges a host key against the ones accepted for the site.
#[must_use]
pub fn judge_host_key(known: &[String], algorithm: &str, fingerprint: &str) -> HostKeyVerdict {
    let presented = host_key_entry(algorithm, fingerprint);
    if known.iter().any(|entry| entry.trim() == presented) {
        HostKeyVerdict::Accepted
    } else if known.iter().all(|entry| entry.trim().is_empty()) {
        HostKeyVerdict::Unknown
    } else {
        HostKeyVerdict::Changed
    }
}

/// Receives the host key during the handshake.
struct Verifier {
    known: Vec<String>,
    /// Algorithm, fingerprint, and whether it was accepted.
    presented: Arc<Mutex<Option<(String, String, bool)>>>,
}

impl client::Handler for Verifier {
    type Error = russh::Error;

    fn check_server_key(
        &mut self,
        key: &russh::keys::PublicKeyOrCertificate,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send {
        let (algorithm, fingerprint) = match key {
            russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } => (
                key.algorithm().as_str().to_owned(),
                key.fingerprint(HashAlg::Sha256).to_string(),
            ),
            // A host certificate is judged by the key it certifies: which
            // authorities to believe is not something a site is asked.
            russh::keys::PublicKeyOrCertificate::Certificate(certificate) => (
                certificate.algorithm().as_str().to_owned(),
                certificate
                    .public_key()
                    .fingerprint(HashAlg::Sha256)
                    .to_string(),
            ),
        };
        let accepted =
            judge_host_key(&self.known, &algorithm, &fingerprint) == HostKeyVerdict::Accepted;
        *self
            .presented
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some((algorithm, fingerprint, accepted));
        std::future::ready(Ok(accepted))
    }
}

/// An established SFTP session.
pub struct SftpSession {
    handle: Handle<Verifier>,
    sftp: Subsystem,
    home: Vec<u8>,
    host_key: (String, String),
    peer: Option<IpAddr>,
    options: SftpOptions,
}

fn ssh(error: impl std::fmt::Display) -> SftpError {
    SftpError::Ssh(error.to_string())
}

/// What an answer other than "done" means: the site's refusal, or a
/// connection that no longer works.
fn refused(what: &str, path: &[u8], error: russh_sftp::client::error::Error) -> SftpError {
    let path = String::from_utf8_lossy(path);
    match error {
        russh_sftp::client::error::Error::Status(status) => {
            let said = if status.error_message.trim().is_empty() {
                status.status_code.to_string()
            } else {
                status.error_message
            };
            SftpError::Refused(format!("{what} {path}: {said}"))
        }
        other => SftpError::Ssh(format!("{what} {path}: {other}")),
    }
}

/// The same for an error met in the middle of a file.
fn remote_io(what: &str, path: &[u8], error: std::io::Error) -> SftpError {
    let inner = error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<russh_sftp::client::error::Error>())
        .cloned();
    match inner {
        Some(inner) => refused(what, path, inner),
        None => SftpError::Io(error),
    }
}

/// Whether a name means "no protection at all": never offered, whatever
/// a list says.
fn is_unprotected(name: &str) -> bool {
    matches!(name, "none" | "clear")
}

/// The ciphers that can be chosen, strongest first.
#[must_use]
pub fn available_ciphers() -> Vec<&'static str> {
    const ORDER: [&str; 9] = [
        "chacha20-poly1305@openssh.com",
        "aes256-gcm@openssh.com",
        "aes128-gcm@openssh.com",
        "aes256-ctr",
        "aes192-ctr",
        "aes128-ctr",
        "aes256-cbc",
        "aes192-cbc",
        "aes128-cbc",
    ];
    in_order(&ORDER, russh::cipher::ALL_CIPHERS)
}

/// The MACs that can be chosen, strongest first.
#[must_use]
pub fn available_macs() -> Vec<&'static str> {
    const ORDER: [&str; 6] = [
        "hmac-sha2-512-etm@openssh.com",
        "hmac-sha2-256-etm@openssh.com",
        "hmac-sha2-512",
        "hmac-sha2-256",
        "hmac-sha1-etm@openssh.com",
        "hmac-sha1",
    ];
    in_order(&ORDER, russh::mac::ALL_MAC_ALGORITHMS)
}

/// What the library has, in the order given first and then its own.
fn in_order<N: AsRef<str>>(order: &[&'static str], available: &'static [&N]) -> Vec<&'static str> {
    let has = |name: &str| available.iter().any(|candidate| candidate.as_ref() == name);
    let mut names: Vec<&'static str> = order.iter().copied().filter(|name| has(name)).collect();
    for candidate in available {
        let name = candidate.as_ref();
        if !is_unprotected(name) && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The algorithms of `wanted` that the library has, in the order wanted.
fn chosen<N: AsRef<str> + Copy>(wanted: &[String], available: &[&N]) -> Vec<N> {
    wanted
        .iter()
        .filter(|name| !is_unprotected(name.trim()))
        .filter_map(|name| {
            available
                .iter()
                .find(|candidate| candidate.as_ref() == name.trim())
                .map(|candidate| **candidate)
        })
        .collect()
}

fn configuration(options: &SftpOptions) -> client::Config {
    let mut preferred = russh::Preferred::default();
    let ciphers = chosen(&options.ciphers, russh::cipher::ALL_CIPHERS);
    if !ciphers.is_empty() {
        preferred.cipher = ciphers.into();
    }
    let macs = chosen(&options.macs, russh::mac::ALL_MAC_ALGORITHMS);
    if !macs.is_empty() {
        preferred.mac = macs.into();
    }
    preferred.compression = if options.compression {
        vec![
            russh::compression::ZLIB_LEGACY,
            russh::compression::ZLIB,
            russh::compression::NONE,
        ]
        .into()
    } else {
        vec![russh::compression::NONE].into()
    };
    client::Config {
        preferred,
        keepalive_interval: options.keepalive,
        ..client::Config::default()
    }
}

impl SftpSession {
    /// Connects, checks the host key against the ones accepted for the
    /// site, logs in and starts SFTP.
    pub async fn connect(
        host: &str,
        port: u16,
        user: &str,
        login: &Login,
        known_host_keys: &[String],
        options: SftpOptions,
    ) -> Result<Self, SftpError> {
        let limit = options.connect_timeout;
        let timed = |doing: &'static str| SftpError::Timeout {
            doing,
            after: limit,
        };

        // The connection: direct, or asked of a proxy.
        let stream = match &options.proxy {
            None => dial_any(host, port, &options, "connecting").await?,
            Some(tunnel) => {
                let mut stream = dial_any(
                    &tunnel.host,
                    tunnel.port,
                    &options,
                    "connecting to the proxy",
                )
                .await?;
                tokio::time::timeout(limit, proxy::open(&mut stream, tunnel, host, port))
                    .await
                    .map_err(|_| timed("asking the proxy for the connection"))??;
                stream
            }
        };
        stream.set_nodelay(true)?;
        // Through a proxy the site's own address is known only when it was
        // given as one.
        let peer = match &options.proxy {
            Some(_) => host.parse().ok(),
            None => stream.peer_addr().ok().map(|address| address.ip()),
        };

        let presented = Arc::new(Mutex::new(None));
        let verifier = Verifier {
            known: known_host_keys.to_vec(),
            presented: presented.clone(),
        };
        let config = Arc::new(configuration(&options));
        let connected =
            tokio::time::timeout(limit, client::connect_stream(config, stream, verifier))
                .await
                .map_err(|_| timed("negotiating SSH"))?;
        let seen = presented
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let (mut handle, host_key) = match (connected, seen) {
            (Ok(handle), Some((algorithm, fingerprint, _))) => (handle, (algorithm, fingerprint)),
            // Refused by the verifier: say which key, and what that means.
            (Err(_), Some((algorithm, fingerprint, false))) => {
                return Err(
                    match judge_host_key(known_host_keys, &algorithm, &fingerprint) {
                        HostKeyVerdict::Changed => SftpError::ChangedHostKey {
                            algorithm,
                            fingerprint,
                        },
                        _ => SftpError::UnknownHostKey {
                            algorithm,
                            fingerprint,
                        },
                    },
                );
            }
            (Err(error), _) => return Err(ssh(error)),
            (Ok(_), None) => return Err(ssh("the site presented no host key")),
        };

        tokio::time::timeout(limit, authenticate(&mut handle, user, login))
            .await
            .map_err(|_| timed("logging in"))??;

        let channel = handle.channel_open_session().await.map_err(ssh)?;
        if options.server.trim().is_empty() {
            channel
                .request_subsystem(true, "sftp")
                .await
                .map_err(|error| SftpError::Ssh(format!("the site has no SFTP: {error}")))?;
        } else {
            channel
                .exec(true, options.server.trim())
                .await
                .map_err(|error| {
                    SftpError::Ssh(format!(
                        "the site did not start `{}`: {error}",
                        options.server.trim()
                    ))
                })?;
        }
        let sftp = Subsystem::new(channel.into_stream()).await.map_err(ssh)?;
        // How long one answer may take: the same patience as for data.
        sftp.set_timeout(options.idle_timeout.as_secs().max(1));
        let home = sftp.canonicalize(".").await.map_or_else(
            |_| b"/".to_vec(),
            russh_sftp::protocol::SftpString::into_bytes,
        );
        Ok(Self {
            handle,
            sftp,
            home,
            host_key,
            peer,
            options,
        })
    }

    /// The directory the site put us in.
    #[must_use]
    pub fn home(&self) -> &[u8] {
        &self.home
    }

    /// The host key the site presented: algorithm and fingerprint.
    #[must_use]
    pub fn host_key(&self) -> (&str, &str) {
        (&self.host_key.0, &self.host_key.1)
    }

    /// The site's address, when known: through a proxy it is known only if
    /// the site was given by address.
    #[must_use]
    pub const fn peer(&self) -> Option<IpAddr> {
        self.peer
    }

    /// Whether the connection is still up.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    /// The absolute form of a path: what `cd` followed by `pwd` would give.
    pub async fn real_path(&self, path: &[u8]) -> Result<Vec<u8>, SftpError> {
        self.sftp
            .canonicalize(path.to_vec())
            .await
            .map(russh_sftp::protocol::SftpString::into_bytes)
            .map_err(|error| refused("cannot enter", path, error))
    }

    /// The entries of a directory, without `.` and `..`.
    pub async fn list(&self, path: &[u8]) -> Result<Vec<Entry>, SftpError> {
        let listing = self
            .sftp
            .read_dir(path.to_vec())
            .await
            .map_err(|error| refused("cannot list", path, error))?;
        Ok(listing
            .map(|item| {
                entry(
                    item.file_name().into_bytes(),
                    item.file_type(),
                    &item.metadata(),
                )
            })
            .filter(|entry| !entry.is_dot_entry())
            .collect())
    }

    /// What is known about one path; `None` if there is no such thing.
    pub async fn stat(&self, path: &[u8]) -> Result<Option<Entry>, SftpError> {
        match self.sftp.metadata(path.to_vec()).await {
            Ok(attributes) => {
                let name = path
                    .rsplit(|byte| *byte == b'/')
                    .next()
                    .unwrap_or(path)
                    .to_vec();
                Ok(Some(entry(name, attributes.file_type(), &attributes)))
            }
            Err(russh_sftp::client::error::Error::Status(status))
                if status.status_code == russh_sftp::protocol::StatusCode::NoSuchFile =>
            {
                Ok(None)
            }
            Err(error) => Err(refused("cannot look at", path, error)),
        }
    }

    /// Downloads a file into `sink`, starting at `offset`. Returns the
    /// number of bytes received.
    pub async fn retrieve(
        &self,
        path: &[u8],
        offset: u64,
        sink: &mut (impl AsyncWrite + Unpin),
    ) -> Result<u64, SftpError> {
        let mut file = self
            .sftp
            .open(path.to_vec())
            .await
            .map_err(|error| refused("cannot open", path, error))?;
        if offset > 0 {
            file.seek(std::io::SeekFrom::Start(offset))
                .await
                .map_err(|error| remote_io("cannot read", path, error))?;
        }
        copy(&mut file, sink, self.options.idle_timeout)
            .await
            .map_err(|failure| match failure {
                CopyError::Stalled => stalled(self.options.idle_timeout),
                CopyError::Reading(error) => remote_io("cannot read", path, error),
                CopyError::Writing(error) => SftpError::Local(error),
            })
    }

    /// Uploads `source` to a file, starting at `offset`: zero replaces the
    /// file, anything else continues it. Returns the number of bytes sent.
    pub async fn store(
        &self,
        path: &[u8],
        offset: u64,
        source: &mut (impl AsyncRead + Unpin),
    ) -> Result<u64, SftpError> {
        let mut flags = OpenFlags::WRITE | OpenFlags::CREATE;
        if offset == 0 {
            flags |= OpenFlags::TRUNCATE;
        }
        let mut file = self
            .sftp
            .open_with_flags(path.to_vec(), flags)
            .await
            .map_err(|error| refused("cannot write", path, error))?;
        if offset > 0 {
            file.seek(std::io::SeekFrom::Start(offset))
                .await
                .map_err(|error| remote_io("cannot write", path, error))?;
        }
        let sent = copy(source, &mut file, self.options.idle_timeout)
            .await
            .map_err(|failure| match failure {
                CopyError::Stalled => stalled(self.options.idle_timeout),
                CopyError::Reading(error) => SftpError::Local(error),
                CopyError::Writing(error) => remote_io("cannot write", path, error),
            })?;
        // Closing is what tells us whether the last writes arrived.
        file.shutdown()
            .await
            .map_err(|error| remote_io("cannot write", path, error))?;
        Ok(sent)
    }

    /// Creates a directory.
    pub async fn mkdir(&self, path: &[u8]) -> Result<(), SftpError> {
        self.sftp
            .create_dir(path.to_vec())
            .await
            .map_err(|error| refused("cannot create", path, error))
    }

    /// Removes an empty directory.
    pub async fn rmdir(&self, path: &[u8]) -> Result<(), SftpError> {
        self.sftp
            .remove_dir(path.to_vec())
            .await
            .map_err(|error| refused("cannot remove", path, error))
    }

    /// Deletes a file.
    pub async fn delete(&self, path: &[u8]) -> Result<(), SftpError> {
        self.sftp
            .remove_file(path.to_vec())
            .await
            .map_err(|error| refused("cannot delete", path, error))
    }

    /// Renames or moves something.
    pub async fn rename(&self, from: &[u8], to: &[u8]) -> Result<(), SftpError> {
        self.sftp
            .rename(from.to_vec(), to.to_vec())
            .await
            .map_err(|error| refused("cannot rename", from, error))
    }

    /// Sets a file's modification time, in seconds since 1970 UTC.
    pub async fn set_modified(&self, path: &[u8], seconds: u32) -> Result<(), SftpError> {
        let attributes = FileAttributes {
            size: None,
            uid: None,
            user: None,
            gid: None,
            group: None,
            permissions: None,
            atime: Some(seconds),
            mtime: Some(seconds),
        };
        self.sftp
            .set_metadata(path.to_vec(), attributes)
            .await
            .map_err(|error| refused("cannot set the date of", path, error))
    }

    /// Runs a command in the site's shell and returns what it printed and
    /// its exit status: FlashFXP's "shell commands over SSH".
    pub async fn execute(&self, command: &str) -> Result<(String, Option<u32>), SftpError> {
        let mut channel = self.handle.channel_open_session().await.map_err(ssh)?;
        channel.exec(true, command).await.map_err(ssh)?;
        // Nothing will be typed at the command: one that reads its input,
        // as the SFTP server of a site that allows nothing else does, ends
        // at once instead of waiting for ever.
        channel.eof().await.map_err(ssh)?;
        let mut output = Vec::new();
        let mut status = None;
        let limit = self.options.idle_timeout;
        loop {
            // A command that goes quiet is the command's doing: the
            // connection is as good as before.
            let message = tokio::time::timeout(limit, channel.wait())
                .await
                .map_err(|_| {
                    SftpError::Refused(format!(
                        "{command}: nothing was heard from the command for {limit:?}"
                    ))
                })?;
            match message {
                Some(russh::ChannelMsg::Data { data }) => output.extend_from_slice(&data),
                Some(russh::ChannelMsg::ExtendedData { data, .. }) => {
                    output.extend_from_slice(&data);
                }
                Some(russh::ChannelMsg::ExitStatus { exit_status }) => status = Some(exit_status),
                Some(russh::ChannelMsg::Failure) => {
                    return Err(SftpError::Refused(format!(
                        "{command}: the site does not run commands"
                    )));
                }
                Some(_) => {}
                None => break,
            }
            // What a command prints goes to the log, not to disk: enough is enough.
            if output.len() > 1024 * 1024 {
                break;
            }
        }
        Ok((String::from_utf8_lossy(&output).into_owned(), status))
    }

    /// Says goodbye and closes the connection.
    pub async fn quit(self) -> Result<(), SftpError> {
        let _ = self.sftp.close().await;
        self.handle
            .disconnect(russh::Disconnect::ByApplication, "", "en")
            .await
            .map_err(ssh)
    }

    /// Sends an SSH keep-alive.
    pub async fn keep_alive(&self) -> Result<(), SftpError> {
        self.handle.send_keepalive(true).await.map_err(ssh)
    }
}

/// A socket for a connection, with the buffer sizes the options ask for.
fn socket_for(target: SocketAddr, options: &SftpOptions) -> std::io::Result<TcpSocket> {
    let socket = if target.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    if let Some(size) = options.send_buffer {
        socket.set_send_buffer_size(size)?;
    }
    if let Some(size) = options.receive_buffer {
        socket.set_recv_buffer_size(size)?;
    }
    // An address of the other family cannot be the source of this connection.
    if let Some(address) = options.bind_address
        && address.is_ipv4() == target.is_ipv4()
    {
        socket.bind(SocketAddr::new(address, 0))?;
    }
    Ok(socket)
}

/// Connects to the first address of `host:port` that answers.
async fn dial_any(
    host: &str,
    port: u16,
    options: &SftpOptions,
    doing: &'static str,
) -> Result<TcpStream, SftpError> {
    let limit = options.connect_timeout;
    let timed = || SftpError::Timeout {
        doing,
        after: limit,
    };
    let addresses = tokio::time::timeout(limit, tokio::net::lookup_host((host, port)))
        .await
        .map_err(|_| timed())??;
    let mut last_error = None;
    for address in addresses {
        let attempt = async { socket_for(address, options)?.connect(address).await };
        match tokio::time::timeout(limit, attempt).await {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(error)) => last_error = Some(SftpError::Io(error)),
            Err(_) => last_error = Some(timed()),
        }
    }
    Err(last_error.unwrap_or_else(|| {
        SftpError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "the host name has no address",
        ))
    }))
}

async fn authenticate(
    handle: &mut Handle<Verifier>,
    user: &str,
    login: &Login,
) -> Result<(), SftpError> {
    let refused = |what: &str| SftpError::Authentication(what.to_owned());
    match login {
        Login::Password(password) => by_password(handle, user, password).await,
        Login::Key {
            key,
            passphrase,
            password,
        } => {
            let private = russh::keys::decode_secret_key(key, passphrase.as_deref())
                .map_err(|error| SftpError::Key(error.to_string()))?;
            // RSA keys sign with SHA-2 where the site allows it.
            let hash = handle
                .best_supported_rsa_hash()
                .await
                .map_err(ssh)?
                .flatten();
            let with_hash = PrivateKeyWithHashAlg::new(Arc::new(private), hash);
            let outcome = handle
                .authenticate_publickey(user, with_hash)
                .await
                .map_err(ssh)?;
            match (outcome.success(), password) {
                (true, _) => Ok(()),
                (false, Some(password)) => by_password(handle, user, password).await,
                (false, None) => Err(refused("the key was not accepted")),
            }
        }
        Login::Agent { socket } => {
            let mut agent = agent(socket.as_deref()).await?;
            let identities = agent
                .request_identities()
                .await
                .map_err(|error| SftpError::Key(format!("the SSH agent: {error}")))?;
            if identities.is_empty() {
                return Err(SftpError::Key("the SSH agent holds no keys".to_owned()));
            }
            for identity in identities {
                let hash = handle
                    .best_supported_rsa_hash()
                    .await
                    .map_err(ssh)?
                    .flatten();
                let outcome = handle
                    .authenticate_publickey_with(
                        user,
                        identity.public_key().into_owned(),
                        hash,
                        &mut agent,
                    )
                    .await
                    .map_err(ssh)?;
                if outcome.success() {
                    return Ok(());
                }
            }
            Err(refused("none of the agent's keys was accepted"))
        }
    }
}

type Agent = AgentClient<Box<dyn AgentStream + Send + Unpin>>;

fn no_agent(error: impl std::fmt::Display) -> SftpError {
    SftpError::Key(format!("no SSH agent: {error}"))
}

/// The SSH agent of this session of the desktop.
#[cfg(unix)]
async fn agent(socket: Option<&Path>) -> Result<Agent, SftpError> {
    let client = match socket {
        Some(path) => AgentClient::connect_uds(path).await,
        None => AgentClient::connect_env().await,
    };
    Ok(client.map_err(no_agent)?.dynamic())
}

/// Pageant if it runs, otherwise the agent that comes with Windows.
#[cfg(windows)]
async fn agent(socket: Option<&Path>) -> Result<Agent, SftpError> {
    const OPENSSH_PIPE: &str = r"\\.\pipe\openssh-ssh-agent";
    if let Some(path) = socket {
        return Ok(AgentClient::connect_named_pipe(path)
            .await
            .map_err(no_agent)?
            .dynamic());
    }
    if let Ok(pageant) = AgentClient::connect_pageant().await {
        return Ok(pageant.dynamic());
    }
    Ok(AgentClient::connect_named_pipe(OPENSSH_PIPE)
        .await
        .map_err(no_agent)?
        .dynamic())
}

/// Password login, and where the site wants it typed "interactively"
/// instead, the same password given to its questions.
async fn by_password(
    handle: &mut Handle<Verifier>,
    user: &str,
    password: &str,
) -> Result<(), SftpError> {
    let outcome = handle
        .authenticate_password(user, password)
        .await
        .map_err(ssh)?;
    let methods = match outcome {
        AuthResult::Success => return Ok(()),
        AuthResult::Failure {
            remaining_methods, ..
        } => remaining_methods,
    };
    if !methods.contains(&russh::MethodKind::KeyboardInteractive) {
        return Err(SftpError::Authentication(
            "the password was not accepted".to_owned(),
        ));
    }
    let mut response = handle
        .authenticate_keyboard_interactive_start(user, None::<String>)
        .await
        .map_err(ssh)?;
    // A site may ask more than once; it may not ask for ever.
    for _ in 0..8 {
        match response {
            KeyboardInteractiveAuthResponse::Success => return Ok(()),
            KeyboardInteractiveAuthResponse::Failure { .. } => break,
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                let answers = prompts.iter().map(|_| password.to_owned()).collect();
                response = handle
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                    .map_err(ssh)?;
            }
        }
    }
    Err(SftpError::Authentication(
        "the password was not accepted".to_owned(),
    ))
}

/// A listing entry in the form the rest of the application uses.
fn entry(name: Vec<u8>, file_type: FileType, attributes: &FileAttributes) -> Entry {
    let kind = match file_type {
        FileType::Dir => EntryKind::Directory,
        FileType::File => EntryKind::File,
        FileType::Symlink => EntryKind::Symlink,
        FileType::Other => EntryKind::Other,
    };
    let mut entry = Entry::new(name, kind);
    entry.size = if kind == EntryKind::Directory {
        None
    } else {
        attributes.size
    };
    entry.modified = attributes
        .mtime
        .and_then(|seconds| ListingTime::from_unix_seconds(u64::from(seconds)));
    entry.mode = attributes
        .permissions
        .and_then(|bits| u16::try_from(bits & 0o7777).ok());
    let named = |name: &Option<String>, number: Option<u32>| {
        name.clone()
            .or_else(|| number.map(|number| number.to_string()))
            .map(String::into_bytes)
    };
    entry.owner = named(&attributes.user, attributes.uid);
    entry.group = named(&attributes.group, attributes.gid);
    entry
}

fn stalled(after: Duration) -> SftpError {
    SftpError::Timeout {
        doing: "transferring data",
        after,
    }
}

/// Which side of a copy failed.
enum CopyError {
    Stalled,
    Reading(std::io::Error),
    Writing(std::io::Error),
}

async fn copy(
    from: &mut (impl AsyncRead + Unpin),
    to: &mut (impl AsyncWrite + Unpin),
    idle: Duration,
) -> Result<u64, CopyError> {
    let mut buffer = vec![0u8; 128 * 1024];
    let mut total = 0u64;
    loop {
        let read = tokio::time::timeout(idle, from.read(&mut buffer))
            .await
            .map_err(|_| CopyError::Stalled)?
            .map_err(CopyError::Reading)?;
        if read == 0 {
            tokio::time::timeout(idle, to.flush())
                .await
                .map_err(|_| CopyError::Stalled)?
                .map_err(CopyError::Writing)?;
            return Ok(total);
        }
        let chunk = buffer.get(..read).unwrap_or(&[]);
        tokio::time::timeout(idle, to.write_all(chunk))
            .await
            .map_err(|_| CopyError::Stalled)?
            .map_err(CopyError::Writing)?;
        total += read as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_keys_are_judged_against_what_was_accepted() {
        let ed = "SHA256:ohD8VZEXGWo6Ez8GSEJQ9WpafgLFsOfLOtGGQCQo6Og";
        let rsa = "SHA256:Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let known = vec![host_key_entry("ssh-ed25519", ed)];

        // Nothing accepted yet: unknown, to be asked about.
        assert_eq!(
            judge_host_key(&[], "ssh-ed25519", ed),
            HostKeyVerdict::Unknown
        );
        assert_eq!(
            judge_host_key(&[String::new(), "  ".to_owned()], "ssh-ed25519", ed),
            HostKeyVerdict::Unknown,
            "blank entries are no entries"
        );
        // The accepted key, exactly.
        assert_eq!(
            judge_host_key(&known, "ssh-ed25519", ed),
            HostKeyVerdict::Accepted
        );
        assert_eq!(
            judge_host_key(&[format!("  ssh-ed25519 {ed} ")], "ssh-ed25519", ed),
            HostKeyVerdict::Accepted
        );
        // Anything else once a key was accepted: changed, never asked about lightly.
        assert_eq!(
            judge_host_key(&known, "ssh-ed25519", rsa),
            HostKeyVerdict::Changed
        );
        assert_eq!(
            judge_host_key(&known, "ssh-rsa", ed),
            HostKeyVerdict::Changed,
            "the same fingerprint under another algorithm is another key"
        );
        // Several keys accepted for one site.
        let both = vec![known[0].clone(), host_key_entry("ssh-rsa", rsa)];
        assert_eq!(
            judge_host_key(&both, "ssh-rsa", rsa),
            HostKeyVerdict::Accepted
        );
    }

    #[test]
    fn only_algorithms_the_library_has_are_asked_for_and_in_the_order_given() {
        let wanted = vec![
            "aes256-ctr".to_owned(),
            "blowfish-cbc".to_owned(),
            " chacha20-poly1305@openssh.com ".to_owned(),
            "not-a-cipher".to_owned(),
        ];
        let chosen = chosen(&wanted, russh::cipher::ALL_CIPHERS);
        let names: Vec<&str> = chosen.iter().map(AsRef::as_ref).collect();
        assert_eq!(names, ["aes256-ctr", "chacha20-poly1305@openssh.com"]);

        let config = configuration(&SftpOptions {
            ciphers: wanted,
            macs: vec!["hmac-sha2-512".to_owned(), "hmac-md5".to_owned()],
            compression: true,
            ..SftpOptions::default()
        });
        let ciphers: Vec<&str> = config.preferred.cipher.iter().map(AsRef::as_ref).collect();
        assert_eq!(ciphers, ["aes256-ctr", "chacha20-poly1305@openssh.com"]);
        let macs: Vec<&str> = config.preferred.mac.iter().map(AsRef::as_ref).collect();
        assert_eq!(macs, ["hmac-sha2-512"]);
        let compression: Vec<&str> = config
            .preferred
            .compression
            .iter()
            .map(AsRef::as_ref)
            .collect();
        assert_eq!(compression.first(), Some(&"zlib@openssh.com"));
        assert!(
            compression.contains(&"none"),
            "a site without compression is still reached"
        );
    }

    #[test]
    fn no_protection_is_never_offered_whatever_a_list_says() {
        let config = configuration(&SftpOptions {
            ciphers: vec![
                "none".to_owned(),
                "clear".to_owned(),
                "aes128-ctr".to_owned(),
            ],
            macs: vec!["none".to_owned(), "hmac-sha2-256".to_owned()],
            ..SftpOptions::default()
        });
        let ciphers: Vec<&str> = config.preferred.cipher.iter().map(AsRef::as_ref).collect();
        assert_eq!(ciphers, ["aes128-ctr"]);
        let macs: Vec<&str> = config.preferred.mac.iter().map(AsRef::as_ref).collect();
        assert_eq!(macs, ["hmac-sha2-256"]);

        // A list of nothing but "none" is no choice: the defaults, which have no "none".
        let only_none = configuration(&SftpOptions {
            ciphers: vec!["none".to_owned()],
            macs: vec!["none".to_owned()],
            ..SftpOptions::default()
        });
        for name in only_none.preferred.cipher.iter().map(AsRef::as_ref) {
            assert!(!is_unprotected(name), "{name}");
        }
        for name in only_none.preferred.mac.iter().map(AsRef::as_ref) {
            assert!(!is_unprotected(name), "{name}");
        }

        // What the interface lists to choose from.
        let ciphers = available_ciphers();
        assert_eq!(ciphers.first(), Some(&"chacha20-poly1305@openssh.com"));
        assert!(ciphers.contains(&"aes256-gcm@openssh.com") && ciphers.contains(&"aes128-cbc"));
        assert!(!ciphers.iter().any(|name| is_unprotected(name)));
        let macs = available_macs();
        assert_eq!(macs.first(), Some(&"hmac-sha2-512-etm@openssh.com"));
        assert!(macs.contains(&"hmac-sha1") && !macs.contains(&"none"));
        // Each of them is a name the library knows.
        assert_eq!(
            chosen(
                &ciphers.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
                russh::cipher::ALL_CIPHERS
            )
            .len(),
            ciphers.len()
        );
        assert_eq!(
            chosen(
                &macs.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
                russh::mac::ALL_MAC_ALGORITHMS
            )
            .len(),
            macs.len()
        );
    }

    #[test]
    fn a_list_with_nothing_usable_leaves_the_defaults() {
        let defaults = configuration(&SftpOptions::default());
        let nothing = configuration(&SftpOptions {
            ciphers: vec!["blowfish-cbc".to_owned()],
            macs: vec!["hmac-md5".to_owned()],
            ..SftpOptions::default()
        });
        assert_eq!(nothing.preferred.cipher, defaults.preferred.cipher);
        assert_eq!(nothing.preferred.mac, defaults.preferred.mac);
        let compression: Vec<&str> = defaults
            .preferred
            .compression
            .iter()
            .map(AsRef::as_ref)
            .collect();
        assert_eq!(compression, ["none"], "off unless asked for");
    }

    #[test]
    fn listing_entries_carry_what_sftp_gives() {
        let attributes = FileAttributes {
            size: Some(1234),
            uid: Some(1000),
            user: None,
            gid: Some(100),
            group: Some("staff".to_owned()),
            permissions: Some(0o100_644),
            atime: None,
            mtime: Some(1_600_000_000),
        };
        let file = entry(b"file.bin".to_vec(), FileType::File, &attributes);
        assert_eq!(file.kind, EntryKind::File);
        assert_eq!(file.size, Some(1234));
        assert_eq!(file.mode, Some(0o644), "the type bits are not permissions");
        assert_eq!(
            file.owner.as_deref(),
            Some(&b"1000"[..]),
            "a number when there is no name"
        );
        assert_eq!(file.group.as_deref(), Some(&b"staff"[..]));
        let time = file.modified.unwrap();
        assert_eq!((time.year, time.month, time.day), (Some(2020), 9, 13));
        assert!(time.utc);

        let folder = entry(b"dir".to_vec(), FileType::Dir, &attributes);
        assert_eq!(folder.kind, EntryKind::Directory);
        assert_eq!(folder.size, None, "a folder has no size to add up");
        assert_eq!(
            entry(b"l".to_vec(), FileType::Symlink, &attributes).kind,
            EntryKind::Symlink
        );
        assert_eq!(
            entry(b"d".to_vec(), FileType::Other, &attributes).kind,
            EntryKind::Other
        );
    }

    #[test]
    fn secrets_are_not_printed() {
        let password = Login::Password("hunter2".to_owned());
        let key = Login::Key {
            key: "-----BEGIN OPENSSH PRIVATE KEY-----".to_owned(),
            passphrase: Some("hunter2".to_owned()),
            password: None,
        };
        for login in [password, key, Login::Agent { socket: None }] {
            let shown = format!("{login:?}");
            assert!(
                !shown.contains("hunter2") && !shown.contains("BEGIN"),
                "{shown}"
            );
        }
    }

    #[test]
    fn errors_that_may_pass_and_errors_that_will_not() {
        assert!(SftpError::Ssh("reset".to_owned()).is_transient());
        assert!(
            SftpError::Timeout {
                doing: "x",
                after: Duration::from_secs(1)
            }
            .is_transient()
        );
        for final_answer in [
            SftpError::Authentication("no".to_owned()),
            SftpError::Refused("no".to_owned()),
            SftpError::Key("no".to_owned()),
            SftpError::UnknownHostKey {
                algorithm: "a".to_owned(),
                fingerprint: "f".to_owned(),
            },
            SftpError::ChangedHostKey {
                algorithm: "a".to_owned(),
                fingerprint: "f".to_owned(),
            },
        ] {
            assert!(!final_answer.is_transient(), "{final_answer}");
        }
        let changed = SftpError::ChangedHostKey {
            algorithm: "ssh-ed25519".to_owned(),
            fingerprint: "SHA256:x".to_owned(),
        };
        assert!(
            changed.to_string().contains("HAS CHANGED"),
            "it must not be missed"
        );
    }
}
