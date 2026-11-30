// SPDX-License-Identifier: GPL-3.0-or-later

//! An FTP session: one control connection and the data connections it opens.

use std::net::{IpAddr, SocketAddr, SocketAddrV4};
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::Duration;

use async_compression::Level;
use async_compression::tokio::bufread::ZlibDecoder;
use async_compression::tokio::write::ZlibEncoder;
use lightfxp_net::proxy::{self as tunnel, Tunnel};
use lightfxp_net::{BoxStream, Lender, Stream, TlsInfo, TlsSession, lend};
use lightfxp_proto::{
    Entry, Features, ListLine, ListingTime, MlsdLine, Reply, ServerKind, epsv_from_reply,
    format_eprt, format_port, parse_list_line, parse_mlsd_line, parse_timestamp, pasv_from_reply,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpSocket, TcpStream};

use crate::command::Command;
use crate::control::{ControlChannel, Observer};
use crate::error::FtpError;
use crate::proxy::{Destination, FtpProxy, script};

/// How the session is protected.
#[derive(Clone)]
pub enum Security {
    /// No encryption: everything, the password included, travels in the clear.
    None,
    /// Plain connection upgraded with `AUTH` before logging in.
    Explicit {
        /// The TLS state for this session.
        tls: Arc<dyn TlsSession>,
        /// The argument of the `AUTH` command.
        mechanism: AuthMechanism,
    },
    /// TLS from the first byte, on a dedicated port (usually 990).
    Implicit {
        /// The TLS state for this session.
        tls: Arc<dyn TlsSession>,
    },
}

impl std::fmt::Debug for Security {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::None => "None",
            Self::Explicit {
                mechanism: AuthMechanism::Tls,
                ..
            } => "Explicit(AUTH TLS)",
            Self::Explicit {
                mechanism: AuthMechanism::Ssl,
                ..
            } => "Explicit(AUTH SSL)",
            Self::Implicit { .. } => "Implicit",
        })
    }
}

/// The argument of the `AUTH` command for explicit TLS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMechanism {
    /// `AUTH TLS`, the standard form (RFC 4217).
    Tls,
    /// `AUTH SSL`, the older form some servers still expect.
    Ssl,
}

/// Who opens the data connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataMode {
    /// The client connects to the server (`PASV`/`EPSV`). Works through NAT
    /// on the client's side.
    Passive,
    /// The server connects to the client (`PORT`/`EPRT`). The client must be
    /// reachable from the server.
    Active,
}

/// How an interrupted upload is continued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadResume {
    /// `REST <offset>` then `STOR`.
    Restart,
    /// `APPE`: the server appends to the file it has.
    Append,
}

/// Which address to connect to after `PASV`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassiveAddress {
    /// Use the address in the reply, unless it is unroutable (private,
    /// loopback, unspecified) while the server itself is not: then the server
    /// is behind NAT and announced its internal address, so use the address
    /// of the control connection.
    Auto,
    /// Always use the address of the control connection.
    ControlHost,
    /// Always use the address in the reply.
    AsSent,
}

/// When to use `EPSV` instead of `PASV`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtendedPassive {
    /// `EPSV` on IPv6 control connections, `PASV` on IPv4 ones.
    Auto,
    /// Always `EPSV`.
    Always,
}

/// When to announce a transfer with `PRET`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pret {
    /// When the server lists `PRET` in `FEAT` or is known to require it.
    Auto,
    /// Always.
    Always,
    /// Never.
    Never,
}

/// How directories are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMethod {
    /// `STAT -l` where that is the server's natural listing, else `MLSD` when
    /// announced, else `LIST`.
    Auto,
    /// `LIST` over a data connection.
    List,
    /// `MLSD` over a data connection.
    Mlsd,
    /// `STAT -l` over the control connection: no data connection at all.
    StatL,
}

/// The representation type of a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferType {
    /// `TYPE A`.
    Ascii,
    /// `TYPE I`.
    Binary,
}

/// Settings of a session. The defaults suit a modern server.
#[derive(Debug, Clone)]
pub struct SessionOptions {
    /// Time allowed for the TCP connection.
    pub connect_timeout: Duration,
    /// Time allowed for a reply to an ordinary command.
    pub reply_timeout: Duration,
    /// Time allowed for a data connection to open.
    pub data_connect_timeout: Duration,
    /// Longest pause tolerated in the middle of a transfer.
    pub data_idle_timeout: Duration,
    /// Time allowed for the reply that ends a transfer, after the data has
    /// been sent or received. Must exceed the server's own timeouts.
    pub transfer_end_timeout: Duration,
    /// Who opens data connections.
    pub data_mode: DataMode,
    /// In active mode, the address announced to the server instead of the
    /// local address of the control connection: the public address when the
    /// client is behind NAT with the ports forwarded.
    pub active_address: Option<IpAddr>,
    /// In active mode, the local ports to listen on. Any free port when absent.
    pub active_ports: Option<RangeInclusive<u16>>,
    /// In active mode, accept the data connection only from the server's own
    /// address. Turn off for servers that send data from another machine.
    pub active_peer_must_match: bool,
    /// How uploads are resumed.
    pub upload_resume: UploadResume,
    /// The transfer type for files. Listings always use ASCII.
    pub file_type: TransferType,
    /// Address used for passive data connections.
    pub passive_address: PassiveAddress,
    /// `EPSV` or `PASV`.
    pub extended_passive: ExtendedPassive,
    /// Use of `PRET`.
    pub pret: Pret,
    /// Listing method.
    pub list_method: ListMethod,
    /// Flags passed to `LIST` and `STAT`, without the path. Empty for none.
    pub list_flags: String,
    /// Send `FEAT`. Turn off for servers that hang or disconnect on it.
    pub use_feat: bool,
    /// Name sent with `CLNT` when the server accepts it.
    pub client_name: Option<String>,
    /// Send `OPTS UTF8 ON` when the server announces UTF8.
    pub request_utf8: bool,
    /// Skip detection and treat the server as this kind.
    pub server_kind: Option<ServerKind>,
    /// Largest directory listing accepted over a data connection, in bytes.
    pub max_listing_bytes: usize,
    /// Time allowed for the server to close a data connection after an
    /// upload, before the client closes it regardless.
    pub data_close_timeout: Duration,
    /// Encrypt directory listings (`PROT P`). Ignored without TLS.
    pub protect_listings: bool,
    /// Encrypt file transfers (`PROT P`). Ignored without TLS.
    pub protect_transfers: bool,
    /// The local address connections are made from. The system chooses when
    /// absent, or when the address is of the other family than the server's.
    pub bind_address: Option<IpAddr>,
    /// Size of the socket send buffer, in bytes. The system's when absent.
    pub send_buffer: Option<u32>,
    /// Size of the socket receive buffer, in bytes. The system's when absent.
    pub receive_buffer: Option<u32>,
    /// FlashFXP "Network friendly QoS": mark the packets of every
    /// connection as bulk data, which routers that care may let wait
    /// behind traffic that cannot.
    pub quality_of_service: bool,
    /// FlashFXP "After login use Clear Command Channel": once logged in
    /// over TLS, ask for the commands to go in the clear again (`CCC`),
    /// so that a router in between can read where data connections go.
    /// The login stays hidden and data connections stay encrypted. A
    /// server that will not do it keeps everything encrypted.
    pub clear_command_channel: bool,
    /// FlashFXP "Send NOOP command during transfer (not recommended)":
    /// while a file moves, a `NOOP` goes out on the control connection
    /// this often, for the routers on the way that drop a connection
    /// which stays silent. `None` sends nothing.
    pub noop_during_transfer: Option<Duration>,
    /// A proxy every connection goes through, data connections included.
    pub proxy: Option<Tunnel>,
    /// Compress directory listings (`MODE Z`), where the server can.
    pub compress_listings: bool,
    /// Compress uploads.
    pub compress_uploads: bool,
    /// Compress downloads.
    pub compress_downloads: bool,
    /// How hard to compress what is sent, 1 (fast) to 9 (small).
    pub compression_level: u8,
    /// Compress even when the server is on the local network, where the
    /// time spent compressing usually costs more than it saves.
    pub compress_on_local_network: bool,
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(30),
            reply_timeout: Duration::from_secs(30),
            data_connect_timeout: Duration::from_secs(30),
            data_idle_timeout: Duration::from_secs(60),
            transfer_end_timeout: Duration::from_secs(60),
            data_mode: DataMode::Passive,
            active_address: None,
            active_ports: None,
            active_peer_must_match: true,
            upload_resume: UploadResume::Restart,
            file_type: TransferType::Binary,
            passive_address: PassiveAddress::Auto,
            extended_passive: ExtendedPassive::Auto,
            pret: Pret::Auto,
            list_method: ListMethod::Auto,
            list_flags: "-al".to_owned(),
            use_feat: true,
            client_name: Some(concat!("LightFXP ", env!("CARGO_PKG_VERSION")).to_owned()),
            request_utf8: true,
            server_kind: None,
            max_listing_bytes: 64 * 1024 * 1024,
            data_close_timeout: Duration::from_secs(10),
            protect_listings: true,
            protect_transfers: true,
            bind_address: None,
            send_buffer: None,
            receive_buffer: None,
            quality_of_service: false,
            clear_command_channel: false,
            noop_during_transfer: None,
            proxy: None,
            compress_listings: false,
            compress_uploads: false,
            compress_downloads: false,
            compression_level: 6,
            compress_on_local_network: false,
        }
    }
}

/// The contents of a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// The entries, without `.` and `..`.
    pub entries: Vec<Entry>,
    /// Lines the parser could not read. A listing with many of these should
    /// be shown raw rather than trusted.
    pub unrecognised: Vec<Vec<u8>>,
    /// The method that produced it.
    pub method: ListMethod,
}

/// An established FTP session.
pub struct Session {
    control: ControlChannel,
    peer: SocketAddr,
    /// The server as it was named when connecting: a proxy is asked for
    /// data connections by this name, since it is the proxy that resolves it.
    host: String,
    port: u16,
    /// The local address of the control connection, when it is a TCP socket.
    local: Option<IpAddr>,
    options: SessionOptions,
    greeting: Reply,
    system: Option<Reply>,
    features: Features,
    kind: ServerKind,
    transfer_type: Option<TransferType>,
    tls: Option<Arc<dyn TlsSession>>,
    control_tls: Option<TlsInfo>,
    data_tls: Option<TlsInfo>,
    buffer_size_sent: bool,
    /// Whether `MODE Z` is in effect.
    compressed: bool,
    /// The server refused `MODE Z` although it announced it.
    compression_refused: bool,
    /// The current `PROT` level: `Some(true)` is `P`, `Some(false)` is `C`.
    protection: Option<bool>,
    /// Whether `SSCN ON` is in effect, as far as this client knows.
    sscn: bool,
    /// The `NOOP`s sent during the transfer in progress whose answers
    /// have not been read.
    noops_owed: u32,
    /// What the encryption of the control connection runs over, kept so
    /// that `CCC` can go on there. Only when `CCC` is wanted.
    below_tls: Option<Lender>,
    /// Whether `CCC` took the encryption off the control connection.
    control_cleared: bool,
}

/// A socket for a connection to or from `peer`, with the buffer sizes the
/// options ask for.
fn socket_for(peer_is_ipv4: bool, options: &SessionOptions) -> std::io::Result<TcpSocket> {
    let socket = if peer_is_ipv4 {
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
    if options.quality_of_service {
        // A network that refuses the mark still carries the connection.
        let _ = mark_as_bulk(&socket, peer_is_ipv4);
    }
    Ok(socket)
}

/// The type of service that says "bulk data: throughput over delay"
/// (`IPTOS_THROUGHPUT`), which is what file transfers are.
pub const BULK_TRAFFIC: u32 = 0x08;

/// Marks the packets of a socket as bulk data.
fn mark_as_bulk(socket: &TcpSocket, ipv4: bool) -> std::io::Result<()> {
    if ipv4 {
        return socket.set_tos_v4(BULK_TRAFFIC);
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        socket.set_tclass_v6(BULK_TRAFFIC)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        Ok(())
    }
}

/// Connects to `target` from the local address and with the buffer sizes
/// the options ask for.
async fn dial(target: SocketAddr, options: &SessionOptions) -> std::io::Result<TcpStream> {
    let socket = socket_for(target.is_ipv4(), options)?;
    // An address of the other family cannot be the source of this connection.
    if let Some(address) = options.bind_address
        && address.is_ipv4() == target.is_ipv4()
    {
        socket.bind(SocketAddr::new(address, 0))?;
    }
    socket.connect(target).await
}

/// Listens on `local` for one connection, with the buffer sizes the options
/// ask for: accepted connections inherit them.
fn listen(local: SocketAddr, options: &SessionOptions) -> std::io::Result<TcpListener> {
    let socket = socket_for(local.is_ipv4(), options)?;
    // As `TcpListener::bind` does: a port just released can be taken again.
    #[cfg(unix)]
    socket.set_reuseaddr(true)?;
    socket.bind(local)?;
    socket.listen(1)
}

fn timed_out(doing: &'static str, after: Duration) -> FtpError {
    FtpError::Timeout { doing, after }
}

/// Connects to the first address of `host:port` that answers.
async fn dial_any(
    host: &str,
    port: u16,
    options: &SessionOptions,
    limit: Duration,
    doing: &'static str,
) -> Result<(TcpStream, SocketAddr), FtpError> {
    let addresses = tokio::time::timeout(limit, tokio::net::lookup_host((host, port)))
        .await
        .map_err(|_| timed_out(doing, limit))??;
    let mut last_error = None;
    for address in addresses {
        match tokio::time::timeout(limit, dial(address, options)).await {
            Ok(Ok(stream)) => return Ok((stream, address)),
            Ok(Err(error)) => last_error = Some(FtpError::Io(error)),
            Err(_) => last_error = Some(timed_out(doing, limit)),
        }
    }
    Err(last_error.unwrap_or_else(|| {
        FtpError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "the host name has no address",
        ))
    }))
}

/// Connects to `host:port`: directly, or by asking the proxy for it.
/// Returns the stream and the address at its other end, which is the
/// proxy's when there is one.
async fn reach(
    host: &str,
    port: u16,
    options: &SessionOptions,
    limit: Duration,
    doing: &'static str,
) -> Result<(TcpStream, SocketAddr), FtpError> {
    let Some(proxy) = &options.proxy else {
        return dial_any(host, port, options, limit, doing).await;
    };
    let (mut stream, address) = dial_any(&proxy.host, proxy.port, options, limit, doing).await?;
    tokio::time::timeout(limit, tunnel::open(&mut stream, proxy, host, port))
        .await
        .map_err(|_| timed_out(doing, limit))??;
    Ok((stream, address))
}

impl Session {
    /// Connects to `host:port` and reads the server's greeting.
    pub async fn connect(
        host: &str,
        port: u16,
        security: Security,
        options: SessionOptions,
        observer: Arc<dyn Observer>,
    ) -> Result<Self, FtpError> {
        let limit = options.connect_timeout;
        let (stream, reached) = reach(host, port, &options, limit, "connecting").await?;
        stream.set_nodelay(true)?;
        let local = stream.local_addr().ok().map(|address| address.ip());
        // Through a proxy the server's own address is known only when it
        // was given as one; otherwise the proxy's stands in for it.
        let peer = match (&options.proxy, host.parse::<IpAddr>()) {
            (Some(_), Ok(address)) => SocketAddr::new(address, port),
            _ => reached,
        };
        if options.proxy.is_some() {
            observer.note(&format!("Connected to {host}:{port} through the proxy"));
        }
        let mut session = Self::over(stream, peer, security, options, observer).await?;
        session.local = local;
        host.clone_into(&mut session.host);
        session.port = port;
        Ok(session)
    }

    /// Starts a session over an already connected stream and reads the greeting.
    ///
    /// `peer` is the server's address: it decides between `PASV` and `EPSV`
    /// and is where passive data connections go when the server's own answer
    /// cannot be used.
    pub async fn over(
        stream: impl Stream + 'static,
        peer: SocketAddr,
        security: Security,
        options: SessionOptions,
        observer: Arc<dyn Observer>,
    ) -> Result<Self, FtpError> {
        let mut control_tls = None;
        let mut below_tls = None;
        // With `CCC` wanted, the encryption gets the stream on loan.
        let mut on_loan = |stream: BoxStream| -> BoxStream {
            if options.clear_command_channel {
                let (lent, lender) = lend(stream);
                below_tls = Some(lender);
                Box::new(lent)
            } else {
                stream
            }
        };
        let mut stream: BoxStream = Box::new(stream);
        if let Security::Implicit { tls } = &security {
            let secured = tls.secure_control(on_loan(stream)).await?;
            observer.note(&secured_note(&secured.info));
            control_tls = Some(secured.info);
            stream = secured.stream;
        }

        let mut control = ControlChannel::new(stream, observer, options.reply_timeout);
        let mut greeting = control.read_reply().await?;
        // `120 Service ready in nnn minutes` may come first.
        while greeting.is_positive_preliminary() {
            greeting = control.read_reply().await?;
        }
        if !greeting.is_positive_completion() {
            return Err(FtpError::rejected("connect", &greeting));
        }

        if let Security::Explicit { tls, mechanism } = &security {
            let argument = match mechanism {
                AuthMechanism::Tls => "TLS",
                AuthMechanism::Ssl => "SSL",
            };
            let command = Command::with_argument("AUTH", argument)?;
            let reply = control.execute(&command).await?;
            // 234 is the standard go-ahead; 334 was used by early drafts.
            if !matches!(reply.code().get(), 234 | 334) {
                return Err(FtpError::rejected(&command.display(), &reply));
            }
            // Nothing may have arrived in the clear behind that reply.
            let (stream, observer, reply_timeout) = control.into_stream()?;
            let secured = tls.secure_control(on_loan(stream)).await?;
            observer.note(&secured_note(&secured.info));
            control_tls = Some(secured.info);
            control = ControlChannel::new(secured.stream, observer, reply_timeout);
        }

        let tls = match security {
            Security::None => None,
            Security::Explicit { tls, .. } | Security::Implicit { tls } => Some(tls),
        };
        let kind = options.server_kind.unwrap_or(ServerKind::Unknown);
        Ok(Self {
            control,
            peer,
            host: peer.ip().to_string(),
            port: peer.port(),
            local: None,
            options,
            greeting,
            system: None,
            features: Features::default(),
            kind,
            transfer_type: None,
            tls,
            control_tls,
            data_tls: None,
            buffer_size_sent: false,
            compressed: false,
            compression_refused: false,
            protection: None,
            sscn: false,
            noops_owed: 0,
            below_tls,
            control_cleared: false,
        })
    }

    /// What TLS negotiated on the control connection, if it is encrypted.
    #[must_use]
    pub fn control_tls(&self) -> Option<&TlsInfo> {
        self.control_tls.as_ref()
    }

    /// What TLS negotiated on the most recent data connection, if it was encrypted.
    #[must_use]
    pub fn last_data_tls(&self) -> Option<&TlsInfo> {
        self.data_tls.as_ref()
    }

    /// The server's greeting.
    #[must_use]
    pub fn greeting(&self) -> &Reply {
        &self.greeting
    }

    /// What the server announced in `FEAT`. Empty before [`Self::negotiate`].
    #[must_use]
    pub fn features(&self) -> &Features {
        &self.features
    }

    /// The server software, as detected or as forced in the options.
    #[must_use]
    pub fn server_kind(&self) -> ServerKind {
        self.kind
    }

    /// The server's address.
    #[must_use]
    pub fn peer(&self) -> SocketAddr {
        self.peer
    }

    /// Logs in. `account` is sent only if the server asks for it.
    pub async fn login(
        &mut self,
        user: &str,
        password: &str,
        account: Option<&str>,
    ) -> Result<Reply, FtpError> {
        let mut command = Command::with_argument("USER", user)?;
        let mut reply = self.control.execute(&command).await?;
        if reply.code() == 331 {
            command = Command::secret("PASS", password)?;
            reply = self.control.execute(&command).await?;
        }
        if reply.code() == 332 {
            let Some(account) = account else {
                return Err(FtpError::rejected(&command.display(), &reply));
            };
            command = Command::secret("ACCT", account)?;
            reply = self.control.execute(&command).await?;
        }
        if reply.is_positive_completion() {
            Ok(reply)
        } else {
            Err(FtpError::rejected(&command.display(), &reply))
        }
    }

    /// Logs in to a site through an FTP proxy: this session is connected to
    /// the proxy, which is told where to go as part of the login.
    pub async fn login_through(
        &mut self,
        proxy: &FtpProxy,
        site: Destination<'_>,
        account: Option<&str>,
    ) -> Result<Reply, FtpError> {
        let mut last: Option<(Command, Reply)> = None;
        for command in script(proxy, site)? {
            // A password nobody asked for is not sent: some proxies let the
            // user in on the name alone and refuse what follows.
            let unasked = command.display().starts_with("PASS")
                && last.as_ref().is_some_and(|(_, reply)| reply.code() != 331);
            if unasked {
                continue;
            }
            let reply = self.control.execute(&command).await?;
            if reply.is_negative() {
                return Err(FtpError::rejected(&command.display(), &reply));
            }
            last = Some((command, reply));
        }
        let Some((mut command, mut reply)) = last else {
            return Err(FtpError::InvalidReply(
                "the proxy login is empty".to_owned(),
            ));
        };
        if reply.code() == 332 {
            let Some(account) = account else {
                return Err(FtpError::rejected(&command.display(), &reply));
            };
            command = Command::secret("ACCT", account)?;
            reply = self.control.execute(&command).await?;
        }
        if reply.is_positive_completion() {
            Ok(reply)
        } else {
            Err(FtpError::rejected(&command.display(), &reply))
        }
    }

    /// Learns what the server is and can do: `SYST`, `FEAT`, then `CLNT` and
    /// `OPTS UTF8 ON` where they apply. Call after logging in; none of the
    /// commands is allowed to fail the session.
    pub async fn negotiate(&mut self) -> Result<(), FtpError> {
        let system = self.control.execute(&Command::new("SYST")).await?;
        self.system = system.is_positive_completion().then_some(system);

        if self.options.use_feat {
            let reply = self.control.execute(&Command::new("FEAT")).await?;
            self.features = Features::from_reply(&reply);
        }
        if self.options.server_kind.is_none() {
            self.kind =
                ServerKind::detect(Some(&self.greeting), self.system.as_ref(), &self.features);
        }

        if self.features.clnt()
            && let Some(name) = self.options.client_name.clone()
        {
            self.control
                .execute(&Command::with_argument("CLNT", name)?)
                .await?;
        }
        if self.options.request_utf8 && self.features.utf8() {
            // Some servers list UTF8 and still refuse this; nothing depends on the answer.
            self.control
                .execute(&Command::with_argument("OPTS", "UTF8 ON")?)
                .await?;
        }
        self.clear_command_channel().await
    }

    /// FlashFXP "After login use Clear Command Channel": asks the server
    /// to go on in the clear on the control connection, and does so if it
    /// agrees. Data connections are told to be protected first, as the
    /// options say, while that can still be said in private.
    async fn clear_command_channel(&mut self) -> Result<(), FtpError> {
        let Some(below) = self.below_tls.take() else {
            return Ok(());
        };
        self.set_protection(self.options.protect_transfers).await?;
        let reply = self.control.execute(&Command::new("CCC")).await?;
        if !reply.is_positive_completion() {
            self.control
                .observer()
                .note("The server does not clear the command channel: it stays encrypted.");
            return Ok(());
        }
        // Long enough for a goodbye, short for a server that says none.
        let limit = self.options.reply_timeout.min(Duration::from_secs(5));
        self.control.leave_encryption(below, limit).await?;
        self.control_cleared = true;
        self.control.observer().note(
            "The command channel is in the clear from here on (CCC). Data connections are not affected.",
        );
        Ok(())
    }

    /// Whether `CCC` took the encryption off the control connection: the
    /// login went encrypted, what follows does not.
    #[must_use]
    pub const fn control_is_cleared(&self) -> bool {
        self.control_cleared
    }

    /// Sends a command typed by the user and returns whatever the server
    /// answers, positive or not.
    pub async fn raw(&mut self, line: impl AsRef<[u8]>) -> Result<Reply, FtpError> {
        let command = Command::raw(line)?;
        let reply = self.control.execute(&command).await?;
        // A command typed by hand can change what the session takes for
        // granted about the server: what it remembers is brought into line,
        // or forgotten so that it is set afresh before the next transfer.
        let argument = String::from_utf8_lossy(&command.to_wire())
            .split_whitespace()
            .nth(1)
            .unwrap_or("")
            .to_ascii_uppercase();
        match command.verb().to_ascii_uppercase().as_str() {
            "TYPE" => self.transfer_type = None,
            "PROT" => self.protection = None,
            "MODE" if reply.is_positive_completion() => self.compressed = argument == "Z",
            "SSCN" if reply.is_positive_completion() => self.sscn = argument == "ON",
            "REIN" => {
                self.transfer_type = None;
                self.protection = None;
                self.compressed = false;
                self.sscn = false;
            }
            _ => {}
        }
        Ok(reply)
    }

    /// Sends a command and requires a `2yz` reply.
    async fn complete(&mut self, command: &Command) -> Result<Reply, FtpError> {
        let reply = self.control.execute(command).await?;
        if reply.is_positive_completion() {
            Ok(reply)
        } else {
            Err(FtpError::rejected(&command.display(), &reply))
        }
    }

    /// The current directory.
    pub async fn pwd(&mut self) -> Result<Vec<u8>, FtpError> {
        let command = Command::new("PWD");
        let reply = self.complete(&command).await?;
        quoted_path(reply.last_line()).ok_or_else(|| FtpError::rejected("PWD", &reply))
    }

    /// Changes directory.
    pub async fn cwd(&mut self, path: impl AsRef<[u8]>) -> Result<(), FtpError> {
        self.complete(&Command::with_argument("CWD", path)?)
            .await
            .map(drop)
    }

    /// Changes to the parent directory.
    pub async fn cdup(&mut self) -> Result<(), FtpError> {
        self.complete(&Command::new("CDUP")).await.map(drop)
    }

    /// Creates a directory.
    pub async fn mkdir(&mut self, path: impl AsRef<[u8]>) -> Result<(), FtpError> {
        self.complete(&Command::with_argument("MKD", path)?)
            .await
            .map(drop)
    }

    /// Removes an empty directory.
    pub async fn rmdir(&mut self, path: impl AsRef<[u8]>) -> Result<(), FtpError> {
        self.complete(&Command::with_argument("RMD", path)?)
            .await
            .map(drop)
    }

    /// Deletes a file.
    pub async fn delete(&mut self, path: impl AsRef<[u8]>) -> Result<(), FtpError> {
        self.complete(&Command::with_argument("DELE", path)?)
            .await
            .map(drop)
    }

    /// Renames or moves a file or directory.
    pub async fn rename(
        &mut self,
        from: impl AsRef<[u8]>,
        to: impl AsRef<[u8]>,
    ) -> Result<(), FtpError> {
        let rnfr = Command::with_argument("RNFR", from)?;
        let reply = self.control.execute(&rnfr).await?;
        if !reply.is_positive_intermediate() {
            return Err(FtpError::rejected(&rnfr.display(), &reply));
        }
        self.complete(&Command::with_argument("RNTO", to)?)
            .await
            .map(drop)
    }

    /// The size of a file in bytes.
    pub async fn size(&mut self, path: impl AsRef<[u8]>) -> Result<u64, FtpError> {
        let command = Command::with_argument("SIZE", path)?;
        let reply = self.complete(&command).await?;
        // `213 4096`, or `213 4096 bytes` from a few servers.
        reply
            .last_line()
            .split(u8::is_ascii_whitespace)
            .find(|token| !token.is_empty())
            .and_then(|token| std::str::from_utf8(token).ok())
            .and_then(|token| token.parse().ok())
            .ok_or_else(|| FtpError::rejected(&command.display(), &reply))
    }

    /// The modification time of a file, in UTC.
    pub async fn modification_time(
        &mut self,
        path: impl AsRef<[u8]>,
    ) -> Result<ListingTime, FtpError> {
        let command = Command::with_argument("MDTM", path)?;
        let reply = self.complete(&command).await?;
        parse_timestamp(reply.last_line().trim_ascii())
            .ok_or_else(|| FtpError::rejected(&command.display(), &reply))
    }

    /// Sends `NOOP`.
    pub async fn noop(&mut self) -> Result<(), FtpError> {
        self.complete(&Command::new("NOOP")).await.map(drop)
    }

    /// Says goodbye. The session cannot be used afterwards.
    pub async fn quit(mut self) -> Result<(), FtpError> {
        self.control.execute(&Command::new("QUIT")).await.map(drop)
    }

    /// Whether compression may be used with this server at all: it says it
    /// can, it has not refused, and it is not on the local network unless
    /// that is wanted too.
    #[must_use]
    pub fn can_compress(&self) -> bool {
        self.features.mode_z()
            && !self.compression_refused
            && (self.options.compress_on_local_network || !is_unroutable(self.peer.ip()))
    }

    /// Switches between compressed (`MODE Z`) and plain (`MODE S`) data
    /// connections, sending the command only when the mode changes. Returns
    /// whether data connections are now compressed: asking for compression
    /// from a server that cannot do it leaves them plain.
    pub async fn set_compression(&mut self, wanted: bool) -> Result<bool, FtpError> {
        let wanted = wanted && self.can_compress();
        if wanted == self.compressed {
            return Ok(wanted);
        }
        let letter = if wanted { "Z" } else { "S" };
        let reply = self
            .control
            .execute(&Command::with_argument("MODE", letter)?)
            .await?;
        if reply.is_positive_completion() {
            self.compressed = wanted;
            if wanted {
                // The level only concerns what the server compresses for us;
                // a server that does not know the option keeps its own.
                let level = self.options.compression_level.clamp(1, 9);
                let option = Command::with_argument("OPTS", format!("MODE Z LEVEL {level}"))?;
                let _ = self.control.execute(&option).await?;
            }
        } else if wanted {
            // Announced and then refused: do not ask again.
            self.compression_refused = true;
        } else {
            return Err(FtpError::rejected("MODE S", &reply));
        }
        Ok(self.compressed)
    }

    /// Stops using compression with this server for the rest of the
    /// session: the next transfer goes back to plain data connections.
    pub fn give_up_compression(&mut self) {
        self.compression_refused = true;
    }

    /// Whether data connections are compressed at the moment.
    #[must_use]
    pub fn is_compressed(&self) -> bool {
        self.compressed
    }

    /// Sets the transfer type, skipping the command when it is already set.
    pub async fn set_type(&mut self, transfer_type: TransferType) -> Result<(), FtpError> {
        if self.transfer_type == Some(transfer_type) {
            return Ok(());
        }
        let letter = match transfer_type {
            TransferType::Ascii => "A",
            TransferType::Binary => "I",
        };
        self.complete(&Command::with_argument("TYPE", letter)?)
            .await?;
        self.transfer_type = Some(transfer_type);
        Ok(())
    }

    /// Chooses the transfer type of the files that follow. The `TYPE`
    /// command is sent with the next transfer, and only if it changes.
    pub fn set_file_type(&mut self, transfer_type: TransferType) {
        self.options.file_type = transfer_type;
    }

    /// The transfer type files are sent and received with.
    #[must_use]
    pub fn file_type(&self) -> TransferType {
        self.options.file_type
    }

    /// Sets a file's modification time with `MFMT`. `stamp` is the time in
    /// UTC as `YYYYMMDDHHMMSS`.
    pub async fn set_modification_time(
        &mut self,
        path: impl AsRef<[u8]>,
        stamp: &str,
    ) -> Result<(), FtpError> {
        let mut argument = stamp.as_bytes().to_vec();
        argument.push(b' ');
        argument.extend_from_slice(path.as_ref());
        self.complete(&Command::with_argument("MFMT", argument)?)
            .await
            .map(drop)
    }

    /// Lists a directory: the current one when `path` is `None`.
    pub async fn list(&mut self, path: Option<&[u8]>) -> Result<Listing, FtpError> {
        let method = match self.options.list_method {
            ListMethod::Auto if self.kind.prefers_stat_listing() => ListMethod::StatL,
            ListMethod::Auto if self.features.mlsd() => ListMethod::Mlsd,
            ListMethod::Auto => ListMethod::List,
            chosen => chosen,
        };

        let mut listing = Listing {
            entries: Vec::new(),
            unrecognised: Vec::new(),
            method,
        };
        match method {
            ListMethod::StatL => {
                let command = Command::with_argument("STAT", self.list_argument(path))?;
                let reply = self.complete(&command).await?;
                for line in reply.body_lines() {
                    add_list_line(&mut listing, line);
                }
            }
            ListMethod::Mlsd => {
                let command = match path {
                    Some(path) => Command::with_argument("MLSD", path)?,
                    None => Command::new("MLSD"),
                };
                let data = self.download_listing(&command).await?;
                for line in lines(&data) {
                    match parse_mlsd_line(line) {
                        MlsdLine::Entry(entry) => listing.entries.push(entry),
                        MlsdLine::SelfOrParent => {}
                        MlsdLine::Unrecognised => listing.unrecognised.push(line.to_vec()),
                    }
                }
            }
            ListMethod::List | ListMethod::Auto => {
                let argument = self.list_argument(path);
                let command = if argument.is_empty() {
                    Command::new("LIST")
                } else {
                    Command::with_argument("LIST", argument)?
                };
                let data = self.download_listing(&command).await?;
                for line in lines(&data) {
                    add_list_line(&mut listing, line);
                }
            }
        }
        Ok(listing)
    }

    /// The flags and the path of a `LIST` or `STAT` command, joined.
    fn list_argument(&self, path: Option<&[u8]>) -> Vec<u8> {
        let mut argument = self.options.list_flags.clone().into_bytes();
        if let Some(path) = path {
            if !argument.is_empty() {
                argument.push(b' ');
            }
            argument.extend_from_slice(path);
        }
        argument
    }

    async fn download_listing(&mut self, command: &Command) -> Result<Vec<u8>, FtpError> {
        self.set_type(TransferType::Ascii).await?;
        self.set_protection(self.options.protect_listings).await?;
        let compressed = self.set_compression(self.options.compress_listings).await?;
        let pending = self.open_data(command).await?;
        self.start_transfer(command).await?;

        let limit = self.options.max_listing_bytes;
        let idle = self.options.data_idle_timeout;
        let mut listing = Vec::new();
        let received = match self.data_stream(pending).await {
            Ok(data) if compressed => {
                let mut inflated = ZlibDecoder::new(BufReader::new(data));
                read_all(&mut inflated, &mut listing, limit, idle).await
            }
            Ok(mut data) => read_all(&mut data, &mut listing, limit, idle).await,
            Err(error) => Err(error),
        };
        self.finish_transfer(command, received).await?;
        Ok(listing)
    }

    /// Downloads a file into `sink`, starting at `offset`. Returns the number
    /// of bytes received.
    pub async fn retrieve(
        &mut self,
        path: impl AsRef<[u8]>,
        offset: u64,
        sink: &mut (impl AsyncWrite + Unpin),
    ) -> Result<u64, FtpError> {
        let command = Command::with_argument("RETR", path)?;
        self.set_type(self.options.file_type).await?;
        self.set_protection(self.options.protect_transfers).await?;
        let compressed = self
            .set_compression(self.options.compress_downloads)
            .await?;
        let pending = self.open_data(&command).await?;
        self.restart_at(offset).await?;
        self.start_transfer(&command).await?;

        let idle = self.options.data_idle_timeout;
        let copied = match self.data_stream(pending).await {
            Ok(data) if compressed => {
                let mut inflated = ZlibDecoder::new(BufReader::new(data));
                self.while_data_moves(copy(&mut inflated, sink, idle)).await
            }
            Ok(mut data) => self.while_data_moves(copy(&mut data, sink, idle)).await,
            Err(error) => Err(error),
        };
        self.finish_transfer(&command, copied).await
    }

    /// Uploads `source` to a file, starting at `offset` in the remote file.
    /// Returns the number of bytes sent.
    pub async fn store(
        &mut self,
        path: impl AsRef<[u8]>,
        offset: u64,
        source: &mut (impl AsyncRead + Unpin),
    ) -> Result<u64, FtpError> {
        // An upload continued with APPE needs no offset: the server appends.
        let append = offset > 0 && self.options.upload_resume == UploadResume::Append;
        let command = Command::with_argument(if append { "APPE" } else { "STOR" }, path)?;
        self.set_type(self.options.file_type).await?;
        self.set_protection(self.options.protect_transfers).await?;
        let compressed = self.set_compression(self.options.compress_uploads).await?;
        let pending = self.open_data(&command).await?;
        self.restart_at(if append { 0 } else { offset }).await?;
        self.start_transfer(&command).await?;

        let idle = self.options.data_idle_timeout;
        let level = Level::Precise(i32::from(self.options.compression_level.clamp(1, 9)));
        let copied = match self.data_stream(pending).await {
            Ok(mut data) => {
                let (copied, closed) = if compressed {
                    let mut deflated = ZlibEncoder::with_quality(&mut data, level);
                    let copied = self
                        .while_data_moves(copy(source, &mut deflated, idle))
                        .await;
                    // Shutting the encoder down writes the end of the
                    // compressed stream, then closes our side.
                    (copied, deflated.shutdown().await)
                } else {
                    let copied = self.while_data_moves(copy(source, &mut data, idle)).await;
                    // Closing our side is what tells the server the file is
                    // complete; under TLS this also sends `close_notify`.
                    (copied, data.shutdown().await)
                };
                // Then wait for the server to close its side. Dropping the
                // socket while unread bytes are pending (in TLS 1.3 the server
                // sends session tickets we never asked for) makes the kernel
                // send a reset, and the reset can destroy the tail of the
                // file before the server has read it.
                let close = self.options.data_close_timeout;
                self.while_data_moves(read_to_end(&mut data, close)).await;
                match (copied, closed) {
                    (Ok(_), Err(error)) => Err(FtpError::Io(error)),
                    (copied, _) => copied,
                }
            }
            Err(error) => Err(error),
        };
        self.finish_transfer(&command, copied).await
    }

    /// Makes the next data connection encrypted or not (`PROT P` / `PROT C`).
    /// Does nothing on a session without TLS, or when the level is already set.
    pub async fn set_protection(&mut self, private: bool) -> Result<(), FtpError> {
        if self.tls.is_none() || self.protection == Some(private) {
            return Ok(());
        }
        if !self.buffer_size_sent {
            // RFC 4217 requires PBSZ before PROT; with TLS its value is always 0.
            self.complete(&Command::with_argument("PBSZ", "0")?).await?;
            self.buffer_size_sent = true;
        }
        let level = if private { "P" } else { "C" };
        self.complete(&Command::with_argument("PROT", level)?)
            .await?;
        self.protection = Some(private);
        Ok(())
    }

    /// Completes a data connection: in active mode waits for the server to
    /// connect, then runs the TLS handshake if the protection level asks for it.
    async fn data_stream(&mut self, pending: Pending) -> Result<BoxStream, FtpError> {
        let stream = match pending {
            Pending::Connected(stream) => stream,
            Pending::Proxied(mut stream) => {
                let limit = self.options.data_connect_timeout;
                let Some(proxy) = self.options.proxy.clone() else {
                    return Err(FtpError::InvalidReply("no proxy to wait on".to_owned()));
                };
                // The proxy only lets in the server it was told to expect.
                tokio::time::timeout(limit, tunnel::accepted(&mut stream, &proxy))
                    .await
                    .map_err(|_| timed_out("waiting for the server to connect", limit))??;
                stream
            }
            Pending::Listening(listener) => {
                let limit = self.options.data_connect_timeout;
                let (stream, from) = tokio::time::timeout(limit, listener.accept())
                    .await
                    .map_err(|_| FtpError::Timeout {
                        doing: "waiting for the server to connect",
                        after: limit,
                    })??;
                // Anyone who can reach the port could otherwise step in and
                // receive, or supply, the file.
                if self.options.active_peer_must_match && from.ip() != self.peer.ip() {
                    return Err(FtpError::UnexpectedDataPeer {
                        expected: self.peer.ip(),
                        actual: from.ip(),
                    });
                }
                stream
            }
        };
        self.secure_data(stream).await
    }

    /// Runs the TLS handshake on a data connection when the protection level asks for it.
    async fn secure_data(&mut self, stream: TcpStream) -> Result<BoxStream, FtpError> {
        if let (Some(tls), Some(true)) = (&self.tls, self.protection) {
            let secured = tls.secure_data(Box::new(stream)).await?;
            self.data_tls = Some(secured.info);
            Ok(secured.stream)
        } else {
            self.data_tls = None;
            Ok(Box::new(stream))
        }
    }

    async fn restart_at(&mut self, offset: u64) -> Result<(), FtpError> {
        if offset == 0 {
            return Ok(());
        }
        let command = Command::with_argument("REST", offset.to_string())?;
        let reply = self.control.execute(&command).await?;
        if reply.is_positive_intermediate() {
            Ok(())
        } else {
            Err(FtpError::rejected(&command.display(), &reply))
        }
    }

    // --- Site-to-site transfers -------------------------------------------
    //
    // In a site-to-site (FXP) transfer the client opens no data connection:
    // it makes one server listen, tells the other to connect to it, and then
    // only watches the two control connections. These are the building
    // blocks; the order they are used in belongs to the transfer engine.

    /// Whether this session's control connection is encrypted.
    #[must_use]
    pub fn is_secure(&self) -> bool {
        self.tls.is_some()
    }

    /// Makes the server listen for the other server and returns the address
    /// to hand over, exactly as announced.
    ///
    /// `upcoming` is the transfer command that will follow, needed by servers
    /// that want `PRET`. With `as_tls_client` the command is `CPSV`: the
    /// server listens as with `PASV` but will act as the TLS client on the
    /// data connection.
    pub async fn listen_for_peer(
        &mut self,
        upcoming: &Command,
        as_tls_client: bool,
    ) -> Result<SocketAddrV4, FtpError> {
        self.announce(upcoming).await?;
        let command = Command::new(if as_tls_client { "CPSV" } else { "PASV" });
        let reply = self.ask_to_listen(&command).await?;
        Ok(pasv_from_reply(&reply)?)
    }

    /// Tells the server to connect to the other server at `target`.
    pub async fn connect_to_peer(&mut self, target: SocketAddrV4) -> Result<(), FtpError> {
        self.complete(&Command::raw(format_port(target))?)
            .await
            .map(drop)
    }

    /// Switches the server between TLS-client (`on`) and TLS-server role for
    /// its next data connections. Nothing is sent when the role is already
    /// the one asked for.
    ///
    /// The state is tracked here because some servers answer the same text
    /// whatever was asked.
    pub async fn set_sscn(&mut self, on: bool) -> Result<(), FtpError> {
        if self.sscn == on {
            return Ok(());
        }
        self.complete(&Command::with_argument(
            "SSCN",
            if on { "ON" } else { "OFF" },
        )?)
        .await?;
        self.sscn = on;
        Ok(())
    }

    /// Sends `REST` for a transfer that starts at `offset`. Nothing is sent for zero.
    pub async fn restart_from(&mut self, offset: u64) -> Result<(), FtpError> {
        self.restart_at(offset).await
    }

    /// Sends a transfer command without waiting for the answer, so that the
    /// two sides of a site-to-site transfer can be started together.
    pub async fn send_transfer_command(&mut self, command: &Command) -> Result<(), FtpError> {
        self.control.send(command).await
    }

    /// Reads the next reply, whatever it is, waiting at most `limit`.
    pub async fn next_reply(&mut self, limit: Duration) -> Result<Reply, FtpError> {
        self.control.read_reply_within(limit).await
    }

    /// Reads the reply that ends a transfer the server has accepted,
    /// waiting at most `limit`. This is what to wait with while the data
    /// of a site-to-site transfer flows elsewhere: with "Send NOOP command
    /// during transfer" the control connection is not left silent
    /// meanwhile, and the answers to those `NOOP`s are not taken for the
    /// verdict.
    pub async fn transfer_verdict(&mut self, limit: Duration) -> Result<Reply, FtpError> {
        let Some(every) = self.options.noop_during_transfer else {
            return self.control.read_reply_within(limit).await;
        };
        let deadline = tokio::time::Instant::now() + limit;
        let mut next_noop = tokio::time::Instant::now() + every;
        let verdict = loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            // Reading a reply can be left off and taken up again: what
            // has arrived stays in the control channel.
            tokio::select! {
                reply = self.control.read_reply_within(left) => {
                    let reply = reply?;
                    if self.noops_owed > 0 && answers_noop(&reply) {
                        self.noops_owed -= 1;
                    } else {
                        break reply;
                    }
                }
                () = tokio::time::sleep_until(next_noop) => {
                    self.send_noop().await;
                    next_noop = tokio::time::Instant::now() + every;
                }
            }
        };
        // Servers that look at the control connection only once the
        // transfer is over answer the `NOOP`s now. One that swallowed them
        // is not waited for long.
        let quiet = Duration::from_secs(3);
        while self.noops_owed > 0 {
            match self.control.read_reply_within(quiet).await {
                Ok(_) => self.noops_owed -= 1,
                Err(FtpError::Timeout { .. }) => {
                    self.control.forget_awaited();
                    self.noops_owed = 0;
                }
                Err(error) => {
                    self.noops_owed = 0;
                    return Err(error);
                }
            }
        }
        Ok(verdict)
    }

    /// Lets the data of a transfer move, sending a `NOOP` on the control
    /// connection at intervals meanwhile if the options say so.
    async fn while_data_moves<T>(&mut self, moving: impl Future<Output = T>) -> T {
        let Some(every) = self.options.noop_during_transfer else {
            return moving.await;
        };
        tokio::pin!(moving);
        let mut next_noop = tokio::time::Instant::now() + every;
        loop {
            tokio::select! {
                done = &mut moving => return done,
                () = tokio::time::sleep_until(next_noop) => {
                    self.send_noop().await;
                    next_noop = tokio::time::Instant::now() + every;
                }
            }
        }
    }

    /// One `NOOP` whose answer is read later, with the transfer's verdict.
    /// A control connection that cannot take it is no reason to stop a
    /// transfer that is moving: the verdict will tell.
    async fn send_noop(&mut self) {
        if self.control.send(&Command::new("NOOP")).await.is_ok() {
            self.noops_owed += 1;
        }
    }

    /// Asks the server to abandon the transfer in progress and reads replies
    /// until the control connection is quiet again.
    pub async fn abort(&mut self) -> Result<(), FtpError> {
        self.control.send(&Command::new("ABOR")).await?;
        self.noops_owed = 0;
        // Every command still owed its reply gets it now: the interrupted
        // transfer (often 426), a command nobody stayed to hear answered,
        // and the ABOR itself (225 or 226). Some servers answer less than
        // that: after a quiet while, what did not come is no longer expected.
        let quiet = Duration::from_secs(3);
        while self.control.awaited() > 0 {
            match self.control.read_reply_within(quiet).await {
                Ok(_) => {}
                Err(FtpError::Timeout { .. }) => {
                    self.control.forget_awaited();
                    break;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Whether replies are still owed to commands sent on the control
    /// connection: whoever sent them stopped waiting (its task was
    /// cancelled). Until [`Self::abort`] has read them, the next command
    /// would take one of them for its own answer.
    #[must_use]
    pub const fn is_out_of_step(&self) -> bool {
        self.control.awaited() > 0
    }

    /// Sends the transfer command and waits for the server to accept it.
    async fn start_transfer(&mut self, command: &Command) -> Result<(), FtpError> {
        let reply = self.control.execute(command).await?;
        if reply.is_positive_preliminary() {
            Ok(())
        } else {
            Err(FtpError::rejected(&command.display(), &reply))
        }
    }

    /// Reads the reply that ends a transfer and combines it with the outcome
    /// of the data connection.
    ///
    /// The reply is read even when the data connection failed, so that the
    /// control connection stays in step; the data error is the one reported.
    async fn finish_transfer<T>(
        &mut self,
        command: &Command,
        data: Result<T, FtpError>,
    ) -> Result<T, FtpError> {
        let reply = self
            .transfer_verdict(self.options.transfer_end_timeout)
            .await;
        let value = data?;
        let reply = reply?;
        if reply.is_positive_completion() {
            Ok(value)
        } else {
            Err(FtpError::rejected(&command.display(), &reply))
        }
    }

    /// Prepares the data connection for the transfer that `command` will
    /// start: connects to the server in passive mode, or starts listening and
    /// tells the server where in active mode.
    async fn open_data(&mut self, command: &Command) -> Result<Pending, FtpError> {
        // A site-to-site transfer may have left the server in TLS-client role;
        // for a connection to this client it must be the TLS server again.
        self.set_sscn(false).await?;
        self.announce(command).await?;
        if self.options.data_mode == DataMode::Active {
            return self.listen_for_server().await;
        }

        let extended =
            self.options.extended_passive == ExtendedPassive::Always || self.peer.is_ipv6();
        let (host, port) = if extended {
            let reply = self.ask_to_listen(&Command::new("EPSV")).await?;
            (self.control_host(), epsv_from_reply(&reply)?)
        } else {
            let reply = self.ask_to_listen(&Command::new("PASV")).await?;
            let announced = pasv_from_reply(&reply)?;
            (
                self.passive_target(IpAddr::V4(*announced.ip())),
                announced.port(),
            )
        };

        let limit = self.options.data_connect_timeout;
        let (stream, _) = reach(
            &host,
            port,
            &self.options,
            limit,
            "opening the data connection",
        )
        .await?;
        Ok(Pending::Connected(stream))
    }

    /// Asks the server to listen for a data connection (`PASV`, `EPSV`,
    /// `CPSV`). A server whose range of ports is small and busy answers 425
    /// for a moment (glftpd: "Can't open passive connection: Address already
    /// in use") and the next port it tries is usually free: the question is
    /// put again a few times before the answer is taken as final.
    async fn ask_to_listen(&mut self, command: &Command) -> Result<Reply, FtpError> {
        const PAUSES_MS: [u64; 5] = [200, 400, 800, 1500, 3000];
        let mut pauses = PAUSES_MS.iter();
        loop {
            let reply = self.control.execute(command).await?;
            if reply.is_positive_completion() {
                return Ok(reply);
            }
            match pauses.next() {
                Some(pause) if reply.code().get() == 425 => {
                    tokio::time::sleep(Duration::from_millis(*pause)).await;
                }
                _ => return Err(FtpError::rejected(&command.display(), &reply)),
            }
        }
    }

    /// Where the control connection goes, as a data connection should be
    /// asked for: the address when connected directly, the name as given
    /// when a proxy resolves it.
    fn control_host(&self) -> String {
        if self.options.proxy.is_some() {
            self.host.clone()
        } else {
            self.peer.ip().to_string()
        }
    }

    /// Active mode: binds a listening socket and announces it with `PORT` or `EPRT`.
    async fn listen_for_server(&mut self) -> Result<Pending, FtpError> {
        if let Some(proxy) = self.options.proxy.clone() {
            // The proxy listens for us and says where; the server is told that.
            let limit = self.options.data_connect_timeout;
            let doing = "asking the proxy to listen";
            let (mut stream, proxy_address) =
                dial_any(&proxy.host, proxy.port, &self.options, limit, doing).await?;
            let asked = tunnel::listen(&mut stream, &proxy, &self.host, self.port);
            let mut announced = tokio::time::timeout(limit, asked)
                .await
                .map_err(|_| timed_out(doing, limit))??;
            // "0.0.0.0" from a proxy means its own address.
            if announced.ip().is_unspecified() {
                announced.set_ip(proxy_address.ip());
            }
            let command = match announced {
                SocketAddr::V4(v4) if self.options.extended_passive != ExtendedPassive::Always => {
                    Command::raw(format_port(v4))?
                }
                other => Command::raw(format_eprt(other))?,
            };
            self.complete(&command).await?;
            return Ok(Pending::Proxied(stream));
        }
        let no_address = || {
            FtpError::Io(std::io::Error::new(
                std::io::ErrorKind::AddrNotAvailable,
                "active mode needs the local address of the control connection",
            ))
        };
        let local = self.local.ok_or_else(no_address)?;
        let listener = match &self.options.active_ports {
            None => listen(SocketAddr::new(local, 0), &self.options)?,
            Some(ports) => {
                let mut bound = None;
                for port in ports.clone() {
                    if let Ok(listener) = listen(SocketAddr::new(local, port), &self.options) {
                        bound = Some(listener);
                        break;
                    }
                }
                bound.ok_or_else(|| {
                    FtpError::Io(std::io::Error::new(
                        std::io::ErrorKind::AddrInUse,
                        "no free port in the range configured for active mode",
                    ))
                })?
            }
        };
        let port = listener.local_addr()?.port();
        let announced = SocketAddr::new(self.options.active_address.unwrap_or(local), port);
        let command = match announced {
            // PORT cannot carry an IPv6 address.
            SocketAddr::V4(v4) if self.options.extended_passive != ExtendedPassive::Always => {
                Command::raw(format_port(v4))?
            }
            other => Command::raw(format_eprt(other))?,
        };
        self.complete(&command).await?;
        Ok(Pending::Listening(listener))
    }

    /// Sends `PRET` for the transfer command that will follow, when the site calls for it.
    async fn announce(&mut self, upcoming: &Command) -> Result<(), FtpError> {
        let wanted = match self.options.pret {
            Pret::Always => true,
            Pret::Never => false,
            Pret::Auto => self.features.pret() || self.kind.requires_pret(),
        };
        if wanted {
            // The argument of PRET is the command line that will follow.
            let mut line = upcoming.to_wire();
            line.truncate(line.len().saturating_sub(2));
            self.complete(&Command::with_argument("PRET", line)?)
                .await?;
        }
        Ok(())
    }

    /// Where to open a passive data connection, given the address the
    /// server announced: an address when connected directly, and possibly
    /// the server's name when a proxy does the connecting.
    fn passive_target(&self, announced: IpAddr) -> String {
        if self.options.proxy.is_none() {
            return self.passive_host(announced).to_string();
        }
        // Whether the server itself is on a private network is known only
        // when it was given as an address.
        let control_is_private = self.host.parse::<IpAddr>().is_ok_and(is_unroutable);
        let replace = match self.options.passive_address {
            PassiveAddress::AsSent => false,
            PassiveAddress::ControlHost => true,
            PassiveAddress::Auto => {
                announced.is_unspecified() || (is_unroutable(announced) && !control_is_private)
            }
        };
        if replace {
            self.control.observer().note(&format!(
                "The server announced {announced} for the data connection; using {} instead.",
                self.host
            ));
            self.host.clone()
        } else {
            announced.to_string()
        }
    }

    /// Applies the passive address policy to the address the server announced.
    fn passive_host(&self, announced: IpAddr) -> IpAddr {
        let control = self.peer.ip();
        // In automatic mode the announced address is replaced when it cannot be
        // right: `0.0.0.0` is never meant literally, and a private address
        // announced by a public server is its address behind NAT.
        let replace = match self.options.passive_address {
            PassiveAddress::AsSent => false,
            PassiveAddress::ControlHost => true,
            PassiveAddress::Auto => {
                announced.is_unspecified() || (is_unroutable(announced) && !is_unroutable(control))
            }
        };
        let chosen = if replace { control } else { announced };
        if chosen != announced {
            self.control.observer().note(&format!(
                "The server announced {announced} for the data connection; using {chosen} instead."
            ));
        }
        chosen
    }
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("peer", &self.peer)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// A data connection that is not established yet.
enum Pending {
    /// Passive mode: the client has connected.
    Connected(TcpStream),
    /// Active mode: the client is listening and the server will connect once
    /// the transfer command has been sent.
    Listening(TcpListener),
    /// Active mode through a proxy: the proxy is listening, and will say on
    /// this connection when the server has connected to it.
    Proxied(TcpStream),
}

fn secured_note(info: &TlsInfo) -> String {
    let how = if info.resumed {
        ", session resumed"
    } else {
        ""
    };
    format!(
        "Connection secured with {} ({}{how}).",
        info.protocol, info.cipher
    )
}

fn add_list_line(listing: &mut Listing, line: &[u8]) {
    match parse_list_line(line) {
        ListLine::Entry(entry) if entry.is_dot_entry() => {}
        ListLine::Entry(entry) => listing.entries.push(entry),
        ListLine::Ignored => {}
        ListLine::Unrecognised => listing.unrecognised.push(line.to_vec()),
    }
}

/// Splits listing data into lines, accepting both CR LF and bare LF.
fn lines(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    data.split(|&byte| byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .filter(|line| !line.is_empty())
}

/// Extracts the path from a `257 "path" ...` reply, undoing the doubled quotes.
fn quoted_path(text: &[u8]) -> Option<Vec<u8>> {
    let start = text.iter().position(|&byte| byte == b'"')? + 1;
    let mut path = Vec::new();
    let mut rest = text.get(start..)?.iter().copied().peekable();
    while let Some(byte) = rest.next() {
        if byte != b'"' {
            path.push(byte);
        } else if rest.peek() == Some(&b'"') {
            rest.next();
            path.push(b'"');
        } else {
            return Some(path);
        }
    }
    None
}

/// Whether an address cannot be reached across the internet.
fn is_unroutable(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => {
            v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified()
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
        }
    }
}

/// Whether a reply read while a transfer runs can be the answer to a
/// `NOOP` sent meanwhile rather than the transfer's verdict: `200`, or the
/// `500`-`503` of a server that will not hear a command just then. A
/// transfer ends with `226` or `250`, or fails with a `4xx` or `55x`.
fn answers_noop(reply: &Reply) -> bool {
    matches!(reply.code().get(), 200 | 500..=503)
}

/// Copies until end of stream, failing if nothing moves for `idle`.
async fn copy(
    from: &mut (impl AsyncRead + Unpin),
    to: &mut (impl AsyncWrite + Unpin),
    idle: Duration,
) -> Result<u64, FtpError> {
    let stalled = || FtpError::Timeout {
        doing: "transferring data",
        after: idle,
    };
    let mut buffer = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = tokio::time::timeout(idle, from.read(&mut buffer))
            .await
            .map_err(|_| stalled())??;
        if read == 0 {
            tokio::time::timeout(idle, to.flush())
                .await
                .map_err(|_| stalled())??;
            return Ok(total);
        }
        let chunk = buffer.get(..read).unwrap_or(&[]);
        tokio::time::timeout(idle, to.write_all(chunk))
            .await
            .map_err(|_| stalled())??;
        total += read as u64;
    }
}

/// Discards whatever the peer still sends, until it closes or `limit` passes.
async fn read_to_end(from: &mut (impl AsyncRead + Unpin), limit: Duration) {
    let mut scratch = [0u8; 1024];
    let drained = async { while matches!(from.read(&mut scratch).await, Ok(read) if read > 0) {} };
    // Giving up is fine: the reply on the control connection decides the outcome.
    let _ = tokio::time::timeout(limit, drained).await;
}

/// Reads a whole data connection into memory, up to `limit` bytes.
async fn read_all(
    from: &mut (impl AsyncRead + Unpin),
    into: &mut Vec<u8>,
    limit: usize,
    idle: Duration,
) -> Result<(), FtpError> {
    let mut buffer = vec![0u8; 32 * 1024];
    loop {
        let read = tokio::time::timeout(idle, from.read(&mut buffer))
            .await
            .map_err(|_| FtpError::Timeout {
                doing: "receiving the listing",
                after: idle,
            })??;
        if read == 0 {
            return Ok(());
        }
        if into.len() + read > limit {
            return Err(FtpError::InvalidReply(format!(
                "the directory listing exceeds {limit} bytes"
            )));
        }
        into.extend_from_slice(buffer.get(..read).unwrap_or(&[]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_paths() {
        assert_eq!(
            quoted_path(b"\"/pub/incoming\" is current directory.").as_deref(),
            Some(&b"/pub/incoming"[..])
        );
        assert_eq!(quoted_path(b"\"/\"").as_deref(), Some(&b"/"[..]));
        assert_eq!(
            quoted_path(b"\"/a \"\"quoted\"\" dir\" created").as_deref(),
            Some(&b"/a \"quoted\" dir"[..])
        );
        assert_eq!(
            quoted_path(b"\"\" is current directory").as_deref(),
            Some(&b""[..])
        );
        assert_eq!(quoted_path(b"no quotes here"), None);
        assert_eq!(quoted_path(b"\"unterminated"), None);
    }

    #[test]
    fn listing_lines() {
        let data = b"a\r\nb\nc\r\n\r\n";
        assert_eq!(lines(data).collect::<Vec<_>>(), [b"a", b"b", b"c"]);
        assert_eq!(lines(b"").count(), 0);
    }

    #[test]
    fn unroutable_addresses() {
        for text in [
            "10.1.2.3",
            "192.168.0.1",
            "172.16.5.5",
            "127.0.0.1",
            "169.254.1.1",
            "0.0.0.0",
            "::1",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(is_unroutable(text.parse().unwrap()), "{text}");
        }
        for text in ["8.8.8.8", "192.0.2.1", "2001:db8::1"] {
            assert!(!is_unroutable(text.parse().unwrap()), "{text}");
        }
    }

    #[tokio::test]
    async fn sockets_get_the_buffer_sizes_asked_for() {
        let options = SessionOptions {
            send_buffer: Some(64 * 1024),
            receive_buffer: Some(128 * 1024),
            ..SessionOptions::default()
        };
        let socket = socket_for(true, &options).unwrap();
        // Linux reports twice what was asked; every system reports at least that.
        assert!(socket.send_buffer_size().unwrap() >= 64 * 1024);
        assert!(socket.recv_buffer_size().unwrap() >= 128 * 1024);

        let small = SessionOptions {
            send_buffer: Some(8 * 1024),
            receive_buffer: Some(8 * 1024),
            ..SessionOptions::default()
        };
        let socket_small = socket_for(true, &small).unwrap();
        assert!(socket_small.send_buffer_size().unwrap() < socket.send_buffer_size().unwrap());
        assert!(socket_small.recv_buffer_size().unwrap() < socket.recv_buffer_size().unwrap());
    }

    #[tokio::test]
    async fn sockets_are_marked_as_bulk_data_only_when_asked() {
        let plain = socket_for(true, &SessionOptions::default()).unwrap();
        assert_eq!(plain.tos_v4().unwrap(), 0);
        let friendly = SessionOptions {
            quality_of_service: true,
            ..SessionOptions::default()
        };
        let marked = socket_for(true, &friendly).unwrap();
        assert_eq!(marked.tos_v4().unwrap(), BULK_TRAFFIC);
        // An IPv6 socket is made and usable whether or not it takes the mark.
        if let Ok(v6) = socket_for(false, &friendly) {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            assert_eq!(v6.tclass_v6().unwrap(), BULK_TRAFFIC);
            drop(v6);
        }
    }

    #[tokio::test]
    async fn a_listener_with_buffer_sizes_accepts_connections() {
        let options = SessionOptions {
            send_buffer: Some(32 * 1024),
            receive_buffer: Some(32 * 1024),
            ..SessionOptions::default()
        };
        let listener = listen("127.0.0.1:0".parse().unwrap(), &options).unwrap();
        let target = listener.local_addr().unwrap();
        let (dialled, accepted) = tokio::join!(dial(target, &options), listener.accept());
        assert_eq!(dialled.unwrap().peer_addr().unwrap(), target);
        accepted.unwrap();
    }

    // Only Linux answers on every address of 127.0.0.0/8 without set-up.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn connections_leave_from_the_bound_address() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target = listener.local_addr().unwrap();

        let bound = SessionOptions {
            bind_address: Some("127.0.0.2".parse().unwrap()),
            ..SessionOptions::default()
        };
        let (dialled, accepted) = tokio::join!(dial(target, &bound), listener.accept());
        dialled.unwrap();
        assert_eq!(accepted.unwrap().1.ip().to_string(), "127.0.0.2");

        // An address of the other family cannot be used and is ignored.
        let other_family = SessionOptions {
            bind_address: Some("::1".parse().unwrap()),
            ..SessionOptions::default()
        };
        let (dialled, accepted) = tokio::join!(dial(target, &other_family), listener.accept());
        dialled.unwrap();
        assert_eq!(accepted.unwrap().1.ip().to_string(), "127.0.0.1");

        // An address this machine does not have is an error, not a silent fallback.
        let missing = SessionOptions {
            bind_address: Some("192.0.2.77".parse().unwrap()),
            ..SessionOptions::default()
        };
        assert!(dial(target, &missing).await.is_err());
    }
}
