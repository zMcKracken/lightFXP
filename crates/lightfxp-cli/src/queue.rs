// SPDX-License-Identifier: GPL-3.0-or-later

//! `lightfxp queue run`: works through a saved queue without the interface.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use lightfxp_config::{Settings, Site, SiteBook, Store, Vault};
use lightfxp_engine::queue::{Place, Queue, Work};
use lightfxp_engine::service::{self, Event, ItemState, LogKind, PaneId, Request};
use lightfxp_engine::{Answer, ConnectionSpec, Credentials};
use lightfxp_net::TrustPolicy;

/// The variable the vault's master password is read from, when the queue
/// names sites of the Site Manager.
pub(crate) const MASTER_PASSWORD_VARIABLE: &str = "LIGHTFXP_MASTER_PASSWORD";

/// What `queue run` was asked.
pub(crate) struct Options<'a> {
    /// The queue file.
    pub(crate) file: &'a Path,
    /// `KEY=ADDRESS` pairs: where the sites named in the file are.
    pub(crate) sites: &'a [String],
    /// The data folder, for the preferences and the Site Manager's sites.
    pub(crate) data_folder: Option<&'a Path>,
    /// What to answer when the rules say to ask about an existing file.
    pub(crate) when_asked: Answer,
    /// Print the dialogue with the servers.
    pub(crate) verbose: bool,
    /// Certificates accepted in addition to the sites' own.
    pub(crate) trust: &'a TrustPolicy,
    /// Reach sites with only outdated encryption with the legacy backend.
    pub(crate) legacy_tls: bool,
    /// SSH host keys accepted in addition to the sites' own, as
    /// `algorithm fingerprint`.
    pub(crate) host_keys: &'a [String],
    /// A private key file for the SFTP sites given by address.
    pub(crate) key: Option<&'a Path>,
}

/// The variable the passphrase of a locked private key is read from.
pub(crate) const KEY_PASSPHRASE_VARIABLE: &str = "LIGHTFXP_KEY_PASSPHRASE";

/// The text of a private key file.
fn read_key(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The sites a queue involves, in order of appearance: key and name.
fn sites_of(queue: &Queue) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut note = |place: &Place| {
        if let Place::Site { key, name } = place
            && !found.iter().any(|(known, _)| known == key)
        {
            found.push((key.clone(), name.clone()));
        }
    };
    for item in queue.items() {
        match &item.work {
            Work::Transfer { source, target, .. } => {
                note(&source.place);
                note(&target.place);
            }
            Work::Delete { at, .. } => note(&at.place),
            Work::Rename { place, .. } | Work::Command { place, .. } => note(place),
        }
    }
    found
}

/// How to connect to the site a queue calls `key`: from the command line
/// if it is given there, otherwise from the Site Manager.
fn spec_for(
    key: &str,
    name: &str,
    given: &BTreeMap<&str, &str>,
    settings: &Settings,
    book: &SiteBook,
    vault: Option<&Vault>,
    options: &Options<'_>,
) -> Result<ConnectionSpec, String> {
    let trust = options.trust;
    let passphrase = std::env::var(KEY_PASSPHRASE_VARIABLE).ok();
    let mut spec = if let Some(address) = given.get(key).or_else(|| given.get(name)) {
        let site = Site::parse(address).map_err(|error| format!("{address}: {error}"))?;
        let mut spec = ConnectionSpec::from_address(&site, settings, &[]);
        // With --key an SFTP site given by address logs in with that key,
        // and falls back on the password of the address if it has one.
        if let (Some(sftp), Some(path)) = (&mut spec.sftp, options.key) {
            sftp.login = lightfxp_engine::Login::Key {
                key: read_key(path)?,
                passphrase,
                password: site.password.clone(),
            };
        }
        spec
    } else {
        let entry = book
            .sites
            .iter()
            .find(|site| site.id == key || site.name == key || site.name == name)
            .ok_or_else(|| {
                format!("the queue names the site `{name}` ({key}): say where it is with --site {key}=ADDRESS")
            })?;
        let secret = |name: &str| vault.and_then(|vault| vault.get(name)).map(str::to_owned);
        // The site's key: from the vault, where the key manager keeps
        // them, or from the file the site names, or from --key.
        let from_vault = entry.private_key_secret().and_then(|name| secret(&name));
        let private_key = if from_vault.is_some() {
            from_vault
        } else {
            let named = Path::new(entry.private_key.trim());
            match (named.is_file(), options.key) {
                (true, _) => Some(read_key(named)?),
                (false, Some(path)) => Some(read_key(path)?),
                (false, None) => None,
            }
        };
        let credentials = Credentials {
            user: None,
            password: secret(&entry.password_key()),
            proxy_password: ConnectionSpec::proxy_profile(settings, &entry.proxy)
                .and_then(|name| secret(&format!("proxy/{name}"))),
            private_key,
            key_passphrase: passphrase,
        };
        let options = book.options_for(&settings.site, entry);
        ConnectionSpec::from_site(entry, options, settings, credentials, &[]).map_err(|error| {
            format!(
                "{}: {error} (set {MASTER_PASSWORD_VARIABLE} to unlock the vault)",
                entry.name
            )
        })?
    };
    // Whatever it is called elsewhere, here it is the site the queue means.
    spec.site_id = Some(key.to_owned());
    name.clone_into(&mut spec.name);
    spec.trust
        .extra_roots
        .extend(trust.extra_roots.iter().cloned());
    spec.trust.pinned.extend(trust.pinned.iter().copied());
    if options.legacy_tls {
        spec.allow_legacy_tls();
    }
    if let Some(sftp) = &mut spec.sftp {
        sftp.host_keys.extend(options.host_keys.iter().cloned());
    }
    Ok(spec)
}

/// Works through a queue file. Fails if any item failed.
#[expect(clippy::too_many_lines, reason = "set up, then one arm per event")]
pub(crate) async fn run(options: Options<'_>) -> Result<(), String> {
    let text = std::fs::read_to_string(options.file)
        .map_err(|error| format!("{}: {error}", options.file.display()))?;
    let queue =
        Queue::from_toml(&text).map_err(|error| format!("{}: {error}", options.file.display()))?;
    if queue.is_empty() {
        println!("The queue is empty.");
        return Ok(());
    }
    let sites = sites_of(&queue);
    if sites.len() > 2 {
        return Err(format!(
            "the queue involves {} sites; two can be connected at a time",
            sites.len()
        ));
    }

    let mut given = BTreeMap::new();
    for pair in options.sites {
        let (key, address) = pair
            .split_once('=')
            .ok_or_else(|| format!("`{pair}` is not KEY=ADDRESS"))?;
        given.insert(key, address);
    }
    // The preferences and the Site Manager, when there is a data folder.
    let store = Store::discover(options.data_folder).ok();
    let load = |what: &str, error: lightfxp_config::StorageError| format!("{what}: {error}");
    let settings = match &store {
        Some(store) => store
            .load_settings()
            .map_err(|error| load("preferences", error))?,
        None => Settings::new(),
    };
    let book = match &store {
        Some(store) => store.load_sites().map_err(|error| load("sites", error))?,
        None => SiteBook::new(),
    };
    let vault = match (&store, std::env::var(MASTER_PASSWORD_VARIABLE)) {
        (Some(store), Ok(password)) if store.has_vault() => Some(
            store
                .open_vault(&password)
                .map_err(|error| load("vault", error))?,
        ),
        _ => None,
    };

    let mut engine = service::start(Arc::new(|| {}));
    let send = |request| {
        engine
            .requests
            .send(request)
            .map_err(|_| "the engine stopped".to_owned())
    };
    send(Request::Configure {
        settings: Box::new(settings.clone()),
        autosave: None,
    })?;
    let mut connecting = 0;
    for (pane, (key, name)) in [PaneId::Left, PaneId::Right].into_iter().zip(&sites) {
        let spec = spec_for(
            key,
            name,
            &given,
            &settings,
            &book,
            vault.as_ref(),
            &options,
        )?;
        send(Request::Connect {
            pane,
            spec: Box::new(spec),
        })?;
        connecting += 1;
    }
    send(Request::LoadQueue { text })?;

    let mut names = BTreeMap::new();
    let mut started = false;
    loop {
        if connecting == 0 && !started {
            started = true;
            send(Request::Start)?;
        }
        let Some(event) = engine.events.recv().await else {
            return Err("the engine stopped".to_owned());
        };
        match event {
            Event::PaneOpened { .. } => connecting -= 1,
            Event::Failed {
                message,
                pane: Some(_),
            } if !started => return Err(message),
            Event::CertificateRefused {
                host,
                fingerprint,
                reason,
                ..
            } => {
                return Err(format!(
                    "{host}: the certificate is not trusted ({reason}); to accept it: --trust {fingerprint}"
                ));
            }
            Event::EncryptionRefused { host, reason, .. } => {
                return Err(format!(
                    "{host}: the server offers only encryption that is no longer considered \
                     secure ({reason}); to connect with the legacy backend: --legacy-tls"
                ));
            }
            Event::HostKeyRefused {
                host,
                algorithm,
                fingerprint,
                changed,
                ..
            } => {
                return Err(if changed {
                    format!(
                        "{host}: THE HOST KEY HAS CHANGED. It is now {algorithm} {fingerprint}, \
                         which is not the key accepted before. Someone may be intercepting the \
                         connection: nothing was sent."
                    )
                } else {
                    format!(
                        "{host}: the host key is not known ({algorithm} {fingerprint}); to \
                         accept it: --host-key \"{algorithm} {fingerprint}\""
                    )
                });
            }
            Event::Log { kind, text, .. } => match kind {
                LogKind::Command if options.verbose => eprintln!("> {text}"),
                LogKind::Reply if options.verbose => eprintln!("< {text}"),
                LogKind::Note if options.verbose => eprintln!("# {text}"),
                LogKind::Error => eprintln!("! {text}"),
                _ => {}
            },
            Event::QueueAdded { items, .. } => {
                for item in items {
                    names.insert(item.id, item.name);
                }
            }
            Event::ItemState { id, state } => {
                let name = names.get(&id).map_or("?", String::as_str);
                match state {
                    ItemState::Done => println!("done     {name}"),
                    ItemState::Skipped(reason) => println!("skipped  {name}: {reason}"),
                    ItemState::Failed(reason) => println!("failed   {reason}"),
                    ItemState::Waiting | ItemState::Active => {}
                }
            }
            Event::Ask { .. } => send(Request::Answer(options.when_asked))?,
            Event::QueueFinished {
                done,
                failed,
                skipped,
                ..
            } => {
                println!("{done} done, {failed} failed, {skipped} skipped");
                return if failed == 0 {
                    Ok(())
                } else {
                    Err(format!("{failed} items failed"))
                };
            }
            _ => {}
        }
    }
}
