// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless command-line client.
//!
//! ```text
//! lightfxp ls   ftpes://user@host:1337/site/incoming
//! lightfxp get  ftpes://user@host/pub/file.bin
//! lightfxp put  file.bin ftpes://user@host/incoming/
//! lightfxp fxp  ftpes://user@one/a/file.bin ftpes://user@two/b/
//! lightfxp raw  ftpes://user@host "SITE WHO"
//! ```
//!
//! Passwords come from the address, or from the `LIGHTFXP_PASSWORD`
//! environment variable when the address has none.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand, ValueEnum};
use lightfxp_engine::fxp::{self, FxpOptions, Side, Unprotectable};
use lightfxp_engine::{LEGACY_TLS_AVAILABLE, LegacyTls};
use lightfxp_ftp::{
    AuthMechanism, FtpError, ListMethod, Observer, Security, Session, SessionOptions,
};
use lightfxp_net::{Fingerprint, TlsError, TrustPolicy, certificates_from_pem};
use lightfxp_proto::{EntryKind, Reply};

use lightfxp_config::{Scheme, Site};

mod import;
mod queue;

#[derive(Debug, Parser)]
#[command(
    name = "lightfxp",
    version,
    about = "FTP, FTPS and site-to-site (FXP) transfers from the command line"
)]
struct Arguments {
    /// Print the dialogue with the servers.
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Trust the certificates in this PEM file in addition to the system's.
    #[arg(long, global = true, value_name = "FILE")]
    ca: Vec<PathBuf>,

    /// Accept the certificate with this SHA-256 fingerprint. May be repeated.
    #[arg(long, global = true, value_name = "FINGERPRINT")]
    trust: Vec<String>,

    /// Reach servers that offer only old TLS versions and ciphers, with the
    /// legacy backend. What passes over such a connection is less protected.
    #[arg(long, global = true)]
    legacy_tls: bool,

    /// How to list directories.
    #[arg(long, global = true, value_enum, default_value = "auto")]
    list: Listing,

    #[command(subcommand)]
    command: Action,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Listing {
    /// Whatever suits the server.
    Auto,
    /// LIST over a data connection.
    List,
    /// MLSD over a data connection.
    Mlsd,
    /// STAT -l over the control connection.
    Stat,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Listener {
    /// The source server listens (the default, as in FlashFXP).
    Source,
    /// The destination server listens.
    Destination,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// List a directory.
    Ls {
        /// The directory to list.
        site: String,
    },
    /// Download a file.
    Get {
        /// The file to download.
        site: String,
        /// Where to save it; defaults to the file's name in the current directory.
        local: Option<PathBuf>,
        /// Continue a partial download.
        #[arg(long)]
        resume: bool,
    },
    /// Upload a file.
    Put {
        /// The file to upload.
        local: PathBuf,
        /// The destination: a file, or a directory ending in `/`.
        site: String,
    },
    /// Transfer a file from one server straight to another.
    Fxp {
        /// The file on the source server.
        source: String,
        /// The destination: a file, or a directory ending in `/`.
        destination: String,
        /// Leave the data connection between the servers unencrypted.
        #[arg(long)]
        clear: bool,
        /// If neither server can encrypt the data connection, transfer in the clear instead of failing.
        #[arg(long)]
        allow_clear: bool,
        /// Which server listens for the other.
        #[arg(long, value_enum, default_value = "source")]
        listener: Listener,
    },
    /// Send commands as typed and print the replies.
    Raw {
        /// The site to connect to.
        site: String,
        /// The commands, one per argument.
        #[arg(required = true)]
        commands: Vec<String>,
    },
    /// Work with saved transfer queues.
    Queue {
        #[command(subcommand)]
        action: QueueAction,
    },
    /// Bring over the data of another program.
    Import {
        #[command(subcommand)]
        source: ImportSource,
    },
}

#[derive(Debug, Subcommand)]
enum ImportSource {
    /// The sites, quick connections and saved queues of FlashFXP. Its files
    /// are only read. Passwords go into the vault: set
    /// `LIGHTFXP_MASTER_PASSWORD` to unlock it.
    Flashfxp {
        /// FlashFXP's data folder (the one with Sites.dat), or a copy of it.
        folder: PathBuf,
        /// LightFXP's data folder.
        #[arg(long, value_name = "DIR")]
        data_folder: Option<PathBuf>,
        /// Only say what would be imported.
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
enum QueueAction {
    /// Work through a queue file from top to bottom.
    Run {
        /// The queue file.
        file: PathBuf,
        /// Where a site named in the file is, as KEY=ADDRESS. May be
        /// repeated. Sites not given here are looked up in the Site Manager.
        #[arg(long = "site", value_name = "KEY=ADDRESS")]
        sites: Vec<String>,
        /// The folder with the preferences and the Site Manager's sites.
        #[arg(long, value_name = "DIR")]
        data_folder: Option<PathBuf>,
        /// What to do about a file that exists when the rules say to ask.
        #[arg(long, value_enum, default_value = "skip")]
        when_asked: WhenAsked,
        /// An SSH host key to accept, as "ALGORITHM FINGERPRINT" (what a
        /// refused connection prints). May be repeated.
        #[arg(long = "host-key", value_name = "KEY")]
        host_keys: Vec<String>,
        /// A private key file to log in to SFTP sites with. Its passphrase,
        /// if it has one, is read from the variable `LIGHTFXP_KEY_PASSPHRASE`.
        #[arg(long, value_name = "FILE")]
        key: Option<PathBuf>,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum WhenAsked {
    /// Replace the file.
    Overwrite,
    /// Continue the file.
    Resume,
    /// Leave the file.
    Skip,
    /// Set the old file aside under another name.
    Rename,
}

/// Prints the dialogue with a server, prefixed with the server's name.
struct Console {
    label: String,
    verbose: bool,
}

impl Observer for Console {
    fn command(&self, text: &str) {
        if self.verbose {
            eprintln!("[{}] > {text}", self.label);
        }
    }

    fn reply(&self, reply: &Reply) {
        if self.verbose {
            for line in reply.text_lossy().lines() {
                eprintln!("[{}] < {} {line}", self.label, reply.code());
            }
        }
    }

    fn note(&self, text: &str) {
        if self.verbose {
            eprintln!("[{}] # {text}", self.label);
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let arguments = Arguments::parse();
    match run(&arguments).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(arguments: &Arguments) -> Result<(), String> {
    let policy = trust_policy(arguments)?;
    if arguments.legacy_tls && !LEGACY_TLS_AVAILABLE {
        return Err("--legacy-tls: this build was made without the legacy TLS backend".to_owned());
    }
    match &arguments.command {
        Action::Ls { site } => list(arguments, &policy, site).await,
        Action::Get {
            site,
            local,
            resume,
        } => download(arguments, &policy, site, local.as_ref(), *resume).await,
        Action::Put { local, site } => upload(arguments, &policy, local, site).await,
        Action::Fxp {
            source,
            destination,
            clear,
            allow_clear,
            listener,
        } => {
            let options = FxpOptions {
                protect: !clear,
                when_unprotectable: if *allow_clear {
                    Unprotectable::Clear
                } else {
                    Unprotectable::Fail
                },
                passive: match listener {
                    Listener::Source => Side::Source,
                    Listener::Destination => Side::Destination,
                },
                ..FxpOptions::default()
            };
            site_to_site(arguments, &policy, source, destination, options).await
        }
        Action::Raw { site, commands } => raw(arguments, &policy, site, commands).await,
        Action::Import {
            source:
                ImportSource::Flashfxp {
                    folder,
                    data_folder,
                    dry_run,
                },
        } => import::run(&import::Options {
            from: folder,
            data_folder: data_folder.as_deref(),
            dry_run: *dry_run,
        }),
        Action::Queue {
            action:
                QueueAction::Run {
                    file,
                    sites,
                    data_folder,
                    when_asked,
                    host_keys,
                    key,
                },
        } => {
            queue::run(queue::Options {
                file,
                sites,
                data_folder: data_folder.as_deref(),
                when_asked: match when_asked {
                    WhenAsked::Overwrite => lightfxp_engine::Answer::Overwrite,
                    WhenAsked::Resume => lightfxp_engine::Answer::Resume,
                    WhenAsked::Skip => lightfxp_engine::Answer::Skip,
                    WhenAsked::Rename => lightfxp_engine::Answer::Rename,
                },
                verbose: arguments.verbose,
                trust: &policy,
                legacy_tls: arguments.legacy_tls,
                host_keys,
                key: key.as_deref(),
            })
            .await
        }
    }
}

fn trust_policy(arguments: &Arguments) -> Result<TrustPolicy, String> {
    let mut policy = TrustPolicy::default();
    for path in &arguments.ca {
        let pem = std::fs::read(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        policy
            .extra_roots
            .extend(certificates_from_pem(&pem).map_err(|error| error.to_string())?);
    }
    for text in &arguments.trust {
        let fingerprint = Fingerprint::from_hex(text)
            .ok_or_else(|| format!("`{text}` is not a SHA-256 fingerprint"))?;
        policy.pinned.push(fingerprint);
    }
    Ok(policy)
}

/// Connects, logs in and negotiates.
async fn open(arguments: &Arguments, policy: &TrustPolicy, site: &Site) -> Result<Session, String> {
    let secure = |mechanism| -> Result<Security, String> {
        let legacy = arguments.legacy_tls.then(LegacyTls::widest);
        let tls = lightfxp_engine::tls_backend(&site.host, policy, legacy.as_ref())
            .map_err(|error| error.to_string())?;
        Ok(match mechanism {
            Some(mechanism) => Security::Explicit { tls, mechanism },
            None => Security::Implicit { tls },
        })
    };
    let security = match site.scheme {
        Scheme::Plain => Security::None,
        Scheme::ExplicitTls => secure(Some(AuthMechanism::Tls))?,
        Scheme::ImplicitTls => secure(None)?,
        Scheme::Sftp => {
            return Err(
                "this command speaks FTP only: an SFTP site is used through `lightfxp queue run`"
                    .to_owned(),
            );
        }
    };
    let options = SessionOptions {
        list_method: match arguments.list {
            Listing::Auto => ListMethod::Auto,
            Listing::List => ListMethod::List,
            Listing::Mlsd => ListMethod::Mlsd,
            Listing::Stat => ListMethod::StatL,
        },
        ..SessionOptions::default()
    };
    let observer = Arc::new(Console {
        label: site.host.clone(),
        verbose: arguments.verbose,
    });

    let password = match &site.password {
        Some(password) => password.clone(),
        None => std::env::var("LIGHTFXP_PASSWORD").unwrap_or_default(),
    };

    let mut session = Session::connect(&site.host, site.port, security, options, observer)
        .await
        .map_err(|error| explain(&site.host, &error))?;
    session
        .login(&site.user, &password, None)
        .await
        .map_err(|error| explain(&site.host, &error))?;
    session
        .negotiate()
        .await
        .map_err(|error| explain(&site.host, &error))?;
    Ok(session)
}

/// Turns an error into a message that says what to do about it.
fn explain(host: &str, error: &FtpError) -> String {
    match error {
        FtpError::Tls(TlsError::UntrustedCertificate {
            fingerprint,
            reason,
            ..
        }) => format!(
            "{host}: the server's certificate is not trusted ({reason}).\n\
             If you recognise this fingerprint, accept the certificate by adding:\n  --trust {fingerprint}"
        ),
        FtpError::Tls(TlsError::Outdated(_)) if LEGACY_TLS_AVAILABLE => format!(
            "{host}: {error}.\n\
             To connect with the legacy backend, which still has old TLS versions and ciphers, add:\n  --legacy-tls"
        ),
        other => format!("{host}: {other}"),
    }
}

fn parse(address: &str) -> Result<Site, String> {
    Site::parse(address).map_err(|error| format!("{address}: {error}"))
}

async fn list(arguments: &Arguments, policy: &TrustPolicy, address: &str) -> Result<(), String> {
    let site = parse(address)?;
    let mut session = open(arguments, policy, &site).await?;
    let path = (!site.path.is_empty()).then_some(site.path.as_slice());
    let listing = session
        .list(path)
        .await
        .map_err(|error| explain(&site.host, &error))?;

    let mut entries = listing.entries;
    entries.sort_by(|a, b| {
        (a.kind != EntryKind::Directory, &a.name).cmp(&(b.kind != EntryKind::Directory, &b.name))
    });
    for entry in &entries {
        let kind = match entry.kind {
            EntryKind::Directory => 'd',
            EntryKind::Symlink => 'l',
            EntryKind::File => '-',
            EntryKind::Other => '?',
        };
        let size = entry.size.map_or_else(String::new, |size| size.to_string());
        println!(
            "{kind} {size:>14}  {}",
            String::from_utf8_lossy(&entry.name)
        );
    }
    for line in &listing.unrecognised {
        eprintln!(
            "warning: unreadable listing line: {}",
            String::from_utf8_lossy(line)
        );
    }
    let _ = session.quit().await;
    Ok(())
}

async fn download(
    arguments: &Arguments,
    policy: &TrustPolicy,
    address: &str,
    local: Option<&PathBuf>,
    resume: bool,
) -> Result<(), String> {
    let site = parse(address)?;
    let (_, name) = site.split_path();
    if name.is_empty() {
        return Err(format!(
            "{address}: the address names a directory, not a file"
        ));
    }
    let local = local
        .cloned()
        .unwrap_or_else(|| PathBuf::from(String::from_utf8_lossy(name).into_owned()));

    let mut session = open(arguments, policy, &site).await?;
    let offset = if resume {
        std::fs::metadata(&local).map_or(0, |metadata| metadata.len())
    } else {
        0
    };
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(offset > 0)
        .truncate(offset == 0)
        .open(&local)
        .await
        .map_err(|error| format!("cannot open {}: {error}", local.display()))?;

    let received = session
        .retrieve(&site.path, offset, &mut file)
        .await
        .map_err(|error| explain(&site.host, &error))?;
    println!("{}: {received} bytes received", local.display());
    let _ = session.quit().await;
    Ok(())
}

/// Appends the name of `local` when the address ends in a directory.
fn remote_target(site: &Site, default_name: &[u8]) -> Vec<u8> {
    let mut target = site.path.clone();
    if target.is_empty() || target.ends_with(b"/") {
        target.extend_from_slice(default_name);
    }
    target
}

async fn upload(
    arguments: &Arguments,
    policy: &TrustPolicy,
    local: &PathBuf,
    address: &str,
) -> Result<(), String> {
    let site = parse(address)?;
    let name = local
        .file_name()
        .ok_or_else(|| format!("{}: not a file", local.display()))?;
    let target = remote_target(&site, name.to_string_lossy().as_bytes());
    let mut file = tokio::fs::File::open(local)
        .await
        .map_err(|error| format!("cannot open {}: {error}", local.display()))?;

    let mut session = open(arguments, policy, &site).await?;
    let sent = session
        .store(&target, 0, &mut file)
        .await
        .map_err(|error| explain(&site.host, &error))?;
    println!("{}: {sent} bytes sent", String::from_utf8_lossy(&target));
    let _ = session.quit().await;
    Ok(())
}

async fn site_to_site(
    arguments: &Arguments,
    policy: &TrustPolicy,
    source: &str,
    destination: &str,
    options: FxpOptions,
) -> Result<(), String> {
    let from = parse(source)?;
    let to = parse(destination)?;
    let (_, name) = from.split_path();
    if name.is_empty() {
        return Err(format!(
            "{source}: the address names a directory, not a file"
        ));
    }
    let target = remote_target(&to, name);

    let mut source_session = open(arguments, policy, &from).await?;
    let mut destination_session = open(arguments, policy, &to).await?;
    let outcome = fxp::transfer(
        &mut source_session,
        &mut destination_session,
        &from.path,
        &target,
        &options,
    )
    .await
    .map_err(|error| error.to_string())?;

    let protection = match outcome.method {
        Some(method) => format!("encrypted, {:?} server as TLS client", method.tls_client()),
        None => "not encrypted".to_owned(),
    };
    let size = outcome.size.map_or_else(
        || "size not checked".to_owned(),
        |size| format!("{size} bytes on the destination"),
    );
    println!("{} -> {}: {size} ({protection})", from.host, to.host);
    let _ = source_session.quit().await;
    let _ = destination_session.quit().await;
    Ok(())
}

async fn raw(
    arguments: &Arguments,
    policy: &TrustPolicy,
    address: &str,
    commands: &[String],
) -> Result<(), String> {
    let site = parse(address)?;
    let mut session = open(arguments, policy, &site).await?;
    if !site.path.is_empty() {
        session
            .cwd(&site.path)
            .await
            .map_err(|error| explain(&site.host, &error))?;
    }
    for command in commands {
        let reply = session
            .raw(command)
            .await
            .map_err(|error| explain(&site.host, &error))?;
        for line in reply.text_lossy().lines() {
            println!("{} {line}", reply.code());
        }
    }
    let _ = session.quit().await;
    Ok(())
}
