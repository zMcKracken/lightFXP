// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Updates": is there a newer LightFXP than this one?
//!
//! The answer comes from the list of releases of the project on GitHub.
//! The program only says so and offers to open the page the new version
//! is on: it never fetches or replaces its own files. Nothing here talks
//! to the network by itself; [`fetch`] does, and only the real program is
//! given it.

use lightfxp_config::choices::{ReleaseChannel, WebProxy};
use lightfxp_config::settings::Updates;
use semver::Version;

/// Where the releases are listed, newest first.
pub const RELEASES: &str = "https://api.github.com/repos/zMcKracken/lightFXP/releases?per_page=30";

/// The page a person downloads a release from. The only address the
/// program ever opens for an update: nothing a server answered is opened.
pub const DOWNLOADS: &str = "https://github.com/zMcKracken/lightFXP/releases";

/// The most that is read of an answer.
pub const LARGEST_ANSWER: u64 = 2 * 1024 * 1024;

/// One release, as far as it matters here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Its version.
    pub version: Version,
    /// Whether it is a beta: a version not meant for everybody yet.
    pub beta: bool,
}

/// The version of the program that is running.
#[must_use]
pub fn running() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_else(|_| Version::new(0, 0, 0))
}

/// The version a release's tag stands for: `v1.2.3`, `1.2.3`,
/// `v1.3.0-beta.2`. A tag that is no version is no release to consider.
#[must_use]
pub fn version_of(tag: &str) -> Option<Version> {
    let tag = tag.trim();
    Version::parse(tag.strip_prefix(['v', 'V']).unwrap_or(tag)).ok()
}

#[derive(serde::Deserialize)]
struct Listed {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
}

/// The releases in GitHub's answer, drafts left out.
///
/// # Errors
///
/// When the answer is not a list of releases.
pub fn releases_in(answer: &str) -> Result<Vec<Release>, String> {
    let listed: Vec<Listed> = serde_json::from_str(answer)
        .map_err(|error| format!("the list of releases cannot be read: {error}"))?;
    Ok(listed
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let version = version_of(&release.tag_name)?;
            // A version that calls itself a beta is one, marked so or not.
            let beta = release.prerelease || !version.pre.is_empty();
            Some(Release { version, beta })
        })
        .collect())
}

/// FlashFXP "Release type": the newest release that is newer than
/// `running`, betas among them only on the beta channel.
#[must_use]
pub fn newer(releases: &[Release], channel: ReleaseChannel, running: &Version) -> Option<Version> {
    releases
        .iter()
        .filter(|release| channel == ReleaseChannel::Beta || !release.beta)
        .map(|release| &release.version)
        .filter(|version| *version > running)
        .max()
        .cloned()
}

/// FlashFXP "Auto check for update every N days": whether a check is due,
/// `last` and `now` being seconds since 1970. A clock set back does not
/// put the next check off for ever.
#[must_use]
pub fn due(last: Option<u64>, now: u64, every_days: u32) -> bool {
    let every = u64::from(every_days.clamp(1, 30)) * 24 * 60 * 60;
    last.is_none_or(|last| last > now || now - last >= every)
}

/// Now, in seconds since 1970.
#[must_use]
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// How the check reaches the web.
#[derive(Clone, PartialEq, Eq)]
pub enum Route {
    /// Straight there.
    Direct,
    /// As the system says: the usual `https_proxy` and `all_proxy`
    /// variables, or straight there without them.
    System,
    /// Through this proxy: `http://[user[:password]@]host:port`.
    Through(String),
}

// The proxy's password must not end up in a log or an error message.
impl std::fmt::Debug for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Direct => f.write_str("Direct"),
            Self::System => f.write_str("System"),
            Self::Through(_) => f.write_str("Through(..)"),
        }
    }
}

/// Keeps what a user name or a password may hold from being read as part
/// of the address it is written into.
fn escaped(text: &str) -> String {
    use std::fmt::Write as _;
    let mut escaped = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            escaped.push(char::from(byte));
        } else {
            // Writing into a `String` cannot fail.
            let _ = write!(escaped, "%{byte:02X}");
        }
    }
    escaped
}

/// FlashFXP "Connections Type": the route the preferences ask for. The
/// proxy's password comes from the vault. A proxy without an address is
/// no proxy.
#[must_use]
pub fn route(settings: &Updates, password: Option<&str>) -> Route {
    match settings.web_proxy {
        WebProxy::Direct => Route::Direct,
        WebProxy::Auto => Route::System,
        WebProxy::Custom => {
            let address = settings.web_proxy_address.trim();
            if address.is_empty() {
                return Route::Direct;
            }
            // An address of IPv6 goes in brackets.
            let host = if address.contains(':') && !address.starts_with('[') {
                format!("[{address}]")
            } else {
                address.to_owned()
            };
            let user = settings.web_proxy_user.trim();
            let who = match (user.is_empty(), password.filter(|word| !word.is_empty())) {
                (true, _) => String::new(),
                (false, None) => format!("{}@", escaped(user)),
                (false, Some(password)) => format!("{}:{}@", escaped(user), escaped(password)),
            };
            Route::Through(format!("http://{who}{host}:{}", settings.web_proxy_port))
        }
    }
}

/// Fetches the text at `address` by `route`: the one thing here that
/// talks to the network. One request, answered within twenty seconds or
/// given up; the server's certificate is checked as the system checks
/// them; no more than [`LARGEST_ANSWER`] is read.
///
/// # Errors
///
/// Why the text could not be had, without the proxy's password in it.
pub fn fetch(address: &str, route: &Route) -> Result<String, String> {
    use ureq::tls::{RootCerts, TlsConfig};

    let proxy = match route {
        Route::Direct => None,
        Route::System => ureq::Proxy::try_from_env(),
        Route::Through(proxy) => Some(
            ureq::Proxy::new(proxy)
                .map_err(|_| "the web proxy of the preferences is not an address".to_owned())?,
        ),
    };
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(lightfxp_net::crypto_provider())
        .build();
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .max_redirects(3)
        .user_agent(format!("LightFXP/{}", running()))
        .tls_config(tls)
        .proxy(proxy)
        .build()
        .new_agent();
    let failed = |error: ureq::Error| match error {
        ureq::Error::StatusCode(404) => {
            "no releases are published there (the answer was 404)".to_owned()
        }
        ureq::Error::StatusCode(code) => format!("the answer was {code}"),
        other => {
            // Whatever it says, not with the proxy and its password in it.
            let said = other.to_string();
            match route {
                Route::Through(proxy) => said.replace(proxy.as_str(), "the web proxy"),
                _ => said,
            }
        }
    };
    let mut answer = agent
        .get(address)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(failed)?;
    answer
        .body_mut()
        .with_config()
        .limit(LARGEST_ANSWER)
        .read_to_string()
        .map_err(failed)
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// A newer version than the one running.
    Newer(Version),
    /// Nothing newer.
    Latest,
    /// The check could not be made, and why.
    Failed(String),
}

/// Something that fetches the text at an address by a route.
pub type Fetch = fn(&str, &Route) -> Result<String, String>;

/// Something that shows a web page to the user.
pub type ShowPage = fn(&str) -> Result<(), String>;

/// What a program needs to check for updates: what fetches the list of
/// releases, where the list is, and what shows a page.
#[derive(Debug, Clone)]
pub struct Means {
    /// Fetches the list.
    pub fetch: Fetch,
    /// Where the list is.
    pub feed: String,
    /// Shows the page of a new version.
    pub show: ShowPage,
}

/// One whole check: fetches the list at `address` and says what it means
/// for the version that is running.
#[must_use]
pub fn check(fetch: Fetch, address: &str, route: &Route, channel: ReleaseChannel) -> Verdict {
    let found = fetch(address, route).and_then(|answer| releases_in(&answer));
    match found {
        Ok(releases) => match newer(&releases, channel, &running()) {
            Some(version) => Verdict::Newer(version),
            None => Verdict::Latest,
        },
        Err(reason) => Verdict::Failed(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    const ANSWER: &str = r#"[
        {"tag_name": "v1.3.0-beta.1", "prerelease": true, "draft": false, "name": "Beta"},
        {"tag_name": "v1.2.0", "prerelease": false, "draft": false},
        {"tag_name": "v9.9.9", "prerelease": false, "draft": true},
        {"tag_name": "nightly", "prerelease": true},
        {"tag_name": "1.1.5"},
        {"tag_name": "v1.2.1-rc.1", "prerelease": false}
    ]"#;

    #[test]
    fn tags_are_read_as_versions() {
        assert_eq!(version_of("v1.2.3"), Some(version("1.2.3")));
        assert_eq!(version_of(" 1.2.3 "), Some(version("1.2.3")));
        assert_eq!(version_of("V2.0.0-beta.1"), Some(version("2.0.0-beta.1")));
        for other in ["", "v", "nightly", "1.2", "v1.2.3.4", "release-1.2.3"] {
            assert_eq!(version_of(other), None, "{other:?}");
        }
        assert!(running() >= version("0.0.1"), "this program has a version");
    }

    #[test]
    fn the_answer_of_github_is_a_list_of_releases_without_the_drafts() {
        let releases = releases_in(ANSWER).unwrap();
        let listed: Vec<(String, bool)> = releases
            .iter()
            .map(|release| (release.version.to_string(), release.beta))
            .collect();
        assert_eq!(
            listed,
            [
                ("1.3.0-beta.1".to_owned(), true),
                ("1.2.0".to_owned(), false),
                ("1.1.5".to_owned(), false),
                // Not marked as one, but its version says it is.
                ("1.2.1-rc.1".to_owned(), true),
            ]
        );
        assert_eq!(releases_in("[]").unwrap(), []);
        // A repository that is not there, or anything that is no list.
        for other in [r#"{"message": "Not Found"}"#, "", "<html>", "[1, 2]"] {
            let refused = releases_in(other).unwrap_err();
            assert!(refused.contains("cannot be read"), "{other:?}: {refused}");
        }
    }

    #[test]
    fn the_newest_release_counts_and_betas_only_for_who_asks() {
        let releases = releases_in(ANSWER).unwrap();
        let stable = ReleaseChannel::Stable;
        let beta = ReleaseChannel::Beta;
        assert_eq!(
            newer(&releases, stable, &version("1.0.0")),
            Some(version("1.2.0"))
        );
        assert_eq!(
            newer(&releases, beta, &version("1.0.0")),
            Some(version("1.3.0-beta.1"))
        );
        // Already there, or ahead of everything published.
        assert_eq!(newer(&releases, stable, &version("1.2.0")), None);
        assert_eq!(newer(&releases, stable, &version("2.0.0")), None);
        assert_eq!(
            newer(&releases, beta, &version("1.2.0")),
            Some(version("1.3.0-beta.1"))
        );
        // A beta is older than the version it leads to.
        assert_eq!(newer(&releases, beta, &version("1.3.0")), None);
        assert_eq!(
            newer(&releases, beta, &version("1.3.0-beta.0")),
            Some(version("1.3.0-beta.1"))
        );
        assert_eq!(newer(&[], beta, &version("0.1.0")), None);
    }

    #[test]
    fn a_check_is_due_after_the_days_of_the_preferences() {
        const DAY: u64 = 24 * 60 * 60;
        let now = 1_800_000_000;
        assert!(due(None, now, 7), "never checked");
        assert!(!due(Some(now - 6 * DAY), now, 7));
        assert!(due(Some(now - 7 * DAY), now, 7));
        assert!(!due(Some(now - 1), now, 1));
        assert!(due(Some(now - DAY), now, 1));
        // Out of range: at least a day, at most thirty.
        assert!(!due(Some(now - DAY + 1), now, 0));
        assert!(due(Some(now - DAY), now, 0));
        assert!(due(Some(now - 30 * DAY), now, 365));
        assert!(!due(Some(now - 29 * DAY), now, 365));
        // A clock that was set back.
        assert!(due(Some(now + 5 * DAY), now, 7));
    }

    #[test]
    fn the_route_is_the_one_of_the_preferences() {
        let mut settings = Updates::default();
        assert_eq!(route(&settings, None), Route::System, "FlashFXP's default");
        settings.web_proxy = WebProxy::Direct;
        assert_eq!(route(&settings, Some("unused")), Route::Direct);

        settings.web_proxy = WebProxy::Custom;
        assert_eq!(
            route(&settings, None),
            Route::Direct,
            "no address, no proxy"
        );
        settings.web_proxy_address = " proxy.example.org ".to_owned();
        assert_eq!(
            route(&settings, None),
            Route::Through("http://proxy.example.org:8080".to_owned())
        );
        settings.web_proxy_port = 3128;
        settings.web_proxy_user = "me".to_owned();
        assert_eq!(
            route(&settings, None),
            Route::Through("http://me@proxy.example.org:3128".to_owned())
        );
        // What a name or a password holds stays inside its own part.
        settings.web_proxy_user = "do main\\me".to_owned();
        assert_eq!(
            route(&settings, Some("p@ss:w/rd")),
            Route::Through(
                "http://do%20main%5Cme:p%40ss%3Aw%2Frd@proxy.example.org:3128".to_owned()
            )
        );
        settings.web_proxy_address = "2001:db8::1".to_owned();
        settings.web_proxy_user.clear();
        assert_eq!(
            route(&settings, Some("ignored without a user")),
            Route::Through("http://[2001:db8::1]:3128".to_owned())
        );
        // The password is not shown by accident.
        let shown = format!("{:?}", route(&settings, Some("secret")));
        assert_eq!(shown, "Through(..)");
    }

    #[test]
    #[expect(
        clippy::unnecessary_wraps,
        reason = "stand-ins for what fetches, which can fail"
    )]
    fn a_check_says_newer_latest_or_why_it_failed() {
        fn ahead(_: &str, _: &Route) -> Result<String, String> {
            Ok(r#"[{"tag_name": "v999.0.0"}, {"tag_name": "v1000.0.0-beta.1"}]"#.to_owned())
        }
        fn behind(_: &str, _: &Route) -> Result<String, String> {
            Ok(r#"[{"tag_name": "v0.0.1"}]"#.to_owned())
        }
        fn unreachable(address: &str, _: &Route) -> Result<String, String> {
            Err(format!("{address} cannot be reached"))
        }
        fn not_found(_: &str, _: &Route) -> Result<String, String> {
            Ok(r#"{"message": "Not Found"}"#.to_owned())
        }
        let direct = Route::Direct;
        assert_eq!(
            check(ahead, "x", &direct, ReleaseChannel::Stable),
            Verdict::Newer(version("999.0.0"))
        );
        assert_eq!(
            check(ahead, "x", &direct, ReleaseChannel::Beta),
            Verdict::Newer(version("1000.0.0-beta.1"))
        );
        assert_eq!(
            check(behind, "x", &direct, ReleaseChannel::Stable),
            Verdict::Latest
        );
        assert_eq!(
            check(unreachable, "there", &direct, ReleaseChannel::Stable),
            Verdict::Failed("there cannot be reached".to_owned())
        );
        assert!(matches!(
            check(not_found, "x", &direct, ReleaseChannel::Stable),
            Verdict::Failed(reason) if reason.contains("cannot be read")
        ));
    }

    /// Reads one request, up to the empty line that ends it.
    fn request_from(stream: &mut std::net::TcpStream) -> String {
        use std::io::Read as _;
        let mut received = Vec::new();
        let mut buffer = [0u8; 1024];
        while !received.windows(4).any(|window| window == b"\r\n\r\n") {
            let read = stream.read(&mut buffer).unwrap();
            if read == 0 {
                break;
            }
            received.extend_from_slice(&buffer[..read]);
        }
        String::from_utf8_lossy(&received).into_owned()
    }

    /// A web server for one request: answers with this status and body,
    /// and hands back what was asked of it. With `tunnels`, it is a proxy:
    /// it is first asked to connect somewhere, agrees, and then gets the
    /// request itself; both are handed back.
    fn serve_once(
        status: &'static str,
        body: &'static str,
        tunnels: bool,
    ) -> (u16, std::sync::mpsc::Receiver<String>) {
        use std::io::Write as _;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (asked, requests) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            if tunnels {
                // Whoever asked may have stopped listening; the answer goes out all the same.
                let _ = asked.send(request_from(&mut stream));
                stream
                    .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                    .unwrap();
            }
            let _ = asked.send(request_from(&mut stream));
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
        });
        (port, requests)
    }

    #[test]
    fn the_list_is_fetched_with_one_plain_request() {
        let (port, request) = serve_once("200 OK", r#"[{"tag_name": "v999.1.0"}]"#, false);
        let address = format!("http://127.0.0.1:{port}/repos/someone/something/releases");
        let answer = fetch(&address, &Route::Direct).unwrap();
        assert_eq!(answer, r#"[{"tag_name": "v999.1.0"}]"#);
        let request = request.recv().unwrap().to_ascii_lowercase();
        assert!(
            request.starts_with("get /repos/someone/something/releases http/1.1\r\n"),
            "{request}"
        );
        assert!(
            request.contains(&format!("user-agent: lightfxp/{}\r\n", running())),
            "{request}"
        );
        assert!(
            request.contains("accept: application/vnd.github+json\r\n"),
            "{request}"
        );
        // Nothing that says who is asking beyond the program's name.
        for header in ["cookie:", "authorization:", "referer:", "from:"] {
            assert!(!request.contains(header), "{header} in {request}");
        }
        // The whole check, with what really fetches.
        let (port, _) = serve_once("200 OK", r#"[{"tag_name": "v999.1.0"}]"#, false);
        let address = format!("http://127.0.0.1:{port}/");
        assert_eq!(
            check(fetch, &address, &Route::Direct, ReleaseChannel::Stable),
            Verdict::Newer(version("999.1.0"))
        );
    }

    #[test]
    fn a_proxy_of_the_preferences_is_asked_instead_and_given_its_name_and_password() {
        // The "proxy" is the only server there is: a request for a host
        // that does not exist can only have reached it.
        let (port, requests) = serve_once("200 OK", "[]", true);
        let route = Route::Through(format!("http://me:p%40ss@127.0.0.1:{port}"));
        let answer = fetch("http://releases.invalid/list", &route).unwrap();
        assert_eq!(answer, "[]");
        // First the way through, asked for with the name and the password
        // (`me:p@ss`, as proxies are told)...
        let connect = requests.recv().unwrap();
        assert!(
            connect.starts_with("CONNECT releases.invalid:80 HTTP/1.1\r\n"),
            "{connect}"
        );
        assert!(
            connect
                .to_ascii_lowercase()
                .contains("proxy-authorization: basic bwu6cebzcw==\r\n"),
            "{connect}"
        );
        // ...then the request itself, which does not repeat them.
        let request = requests.recv().unwrap();
        assert!(request.starts_with("GET /list HTTP/1.1\r\n"), "{request}");
        assert!(
            !request.to_ascii_lowercase().contains("proxy-authorization"),
            "{request}"
        );
    }

    #[test]
    fn what_goes_wrong_is_said_without_the_password_of_the_proxy() {
        // Releases that are not there: a repository that is private, say.
        let (port, _) = serve_once("404 Not Found", r#"{"message": "Not Found"}"#, false);
        let refused = fetch(&format!("http://127.0.0.1:{port}/"), &Route::Direct).unwrap_err();
        assert!(refused.contains("404"), "{refused}");
        let (port, _) = serve_once("503 Service Unavailable", "busy", false);
        let busy = fetch(&format!("http://127.0.0.1:{port}/"), &Route::Direct).unwrap_err();
        assert_eq!(busy, "the answer was 503");

        // Nobody there at all.
        let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let dead = nobody.local_addr().unwrap().port();
        drop(nobody);
        let unreachable = fetch(&format!("http://127.0.0.1:{dead}/"), &Route::Direct);
        assert!(unreachable.is_err());
        // A proxy that is not there, with a password in its address.
        let route = Route::Through(format!("http://me:hunter2@127.0.0.1:{dead}"));
        let through = fetch("http://releases.invalid/list", &route).unwrap_err();
        assert!(!through.contains("hunter2"), "{through}");
        // A proxy that is no address.
        let nonsense = fetch(
            "http://releases.invalid/",
            &Route::Through("not a proxy".to_owned()),
        );
        assert_eq!(
            nonsense.unwrap_err(),
            "the web proxy of the preferences is not an address"
        );
    }
}
