// SPDX-License-Identifier: GPL-3.0-or-later

//! The `FEAT` reply (RFC 2389): which extensions a server announces.
//!
//! `FEAT` is advisory. Servers omit features they support and, less often,
//! announce ones they do not, so the session treats this as a hint and lets
//! per-site options override it.

use std::collections::BTreeMap;

use crate::reply::Reply;

/// The features a server listed in its `FEAT` reply.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Features {
    /// Upper-cased feature name to its parameters, as sent.
    entries: BTreeMap<String, String>,
}

/// One fact offered by `MLST`/`MLSD`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlstFact {
    /// The fact name, lower-cased (`type`, `size`, `modify`, `unix.mode`, ...).
    pub name: String,
    /// Whether the server sends it without being asked through `OPTS MLST`.
    pub enabled: bool,
}

impl Features {
    /// Reads the features out of a `FEAT` reply.
    ///
    /// Returns an empty set for anything other than a multi-line `211`: a
    /// server without `FEAT` answers `500` or `502`, and one with nothing to
    /// announce answers a single-line `211`.
    #[must_use]
    pub fn from_reply(reply: &Reply) -> Self {
        let mut features = Self::default();
        if reply.code() != 211 {
            return features;
        }
        for line in reply.body_lines() {
            features.add_line(line);
        }
        features
    }

    fn add_line(&mut self, line: &[u8]) {
        let line = String::from_utf8_lossy(line);
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        let (name, parameters) = match line.split_once(|c: char| c.is_ascii_whitespace()) {
            Some((name, parameters)) => (name, parameters.trim()),
            None => (line, ""),
        };
        let name = name.to_ascii_uppercase();
        // A feature can legitimately appear on several lines (`AUTH TLS`, `AUTH SSL`).
        match self.entries.get_mut(&name) {
            Some(existing) if !parameters.is_empty() => {
                if !existing.is_empty() {
                    existing.push(' ');
                }
                existing.push_str(parameters);
            }
            Some(_) => {}
            None => {
                self.entries.insert(name, parameters.to_owned());
            }
        }
    }

    /// Whether no feature was announced.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The announced feature names, upper-cased, in alphabetical order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Whether a feature was announced. The name is matched case-insensitively.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(&name.to_ascii_uppercase())
    }

    /// The parameters of a feature, if it was announced. Empty when it has none.
    #[must_use]
    pub fn parameters(&self, name: &str) -> Option<&str> {
        self.entries
            .get(&name.to_ascii_uppercase())
            .map(String::as_str)
    }

    /// Whether a feature's parameters contain a token, split on spaces, commas and semicolons.
    #[must_use]
    pub fn has_parameter(&self, name: &str, token: &str) -> bool {
        self.parameters(name).is_some_and(|parameters| {
            parameters
                .split(|c: char| c.is_ascii_whitespace() || c == ',' || c == ';')
                .any(|candidate| candidate.eq_ignore_ascii_case(token))
        })
    }

    /// `AUTH TLS` is announced.
    #[must_use]
    pub fn auth_tls(&self) -> bool {
        self.has_parameter("AUTH", "TLS") || self.has_parameter("AUTH", "TLS-C")
    }

    /// `AUTH SSL` is announced.
    #[must_use]
    pub fn auth_ssl(&self) -> bool {
        self.has_parameter("AUTH", "SSL") || self.has_parameter("AUTH", "TLS-P")
    }

    /// Restarting stream-mode transfers with `REST` is announced.
    #[must_use]
    pub fn rest_stream(&self) -> bool {
        self.has_parameter("REST", "STREAM")
    }

    /// `MODE Z` (deflate) is announced.
    #[must_use]
    pub fn mode_z(&self) -> bool {
        self.has_parameter("MODE", "Z")
    }

    /// `OPTS UTF8` is announced.
    #[must_use]
    pub fn utf8(&self) -> bool {
        self.has("UTF8")
    }

    /// `MLSD` listings are available.
    #[must_use]
    pub fn mlsd(&self) -> bool {
        // RFC 3659 announces both commands through the single `MLST` line;
        // some servers add a separate `MLSD` line.
        self.has("MLST") || self.has("MLSD")
    }

    /// The facts `MLST`/`MLSD` can report.
    #[must_use]
    pub fn mlst_facts(&self) -> Vec<MlstFact> {
        let Some(parameters) = self.parameters("MLST") else {
            return Vec::new();
        };
        // RFC 3659 separates facts with semicolons; DrFTPD uses commas.
        parameters
            .split([';', ','])
            .map(str::trim)
            .filter(|fact| !fact.is_empty())
            .map(|fact| match fact.strip_suffix('*') {
                Some(name) => MlstFact {
                    name: name.to_ascii_lowercase(),
                    enabled: true,
                },
                None => MlstFact {
                    name: fact.to_ascii_lowercase(),
                    enabled: false,
                },
            })
            .collect()
    }

    /// `PRET` must precede data commands (distributed servers such as drftpd).
    #[must_use]
    pub fn pret(&self) -> bool {
        self.has("PRET")
    }

    /// `SSCN` is available for TLS-protected site-to-site transfers.
    #[must_use]
    pub fn sscn(&self) -> bool {
        self.has("SSCN")
    }

    /// `CPSV` is available for TLS-protected site-to-site transfers.
    #[must_use]
    pub fn cpsv(&self) -> bool {
        self.has("CPSV")
    }

    /// `SITE XDUPE` is announced.
    ///
    /// glftpd supports it without announcing it, so a negative answer here
    /// does not settle the question for that server.
    #[must_use]
    pub fn xdupe(&self) -> bool {
        self.has("XDUPE") || self.has_parameter("SITE", "XDUPE")
    }

    /// `EPSV` is available.
    #[must_use]
    pub fn epsv(&self) -> bool {
        self.has("EPSV")
    }

    /// `EPRT` is available.
    #[must_use]
    pub fn eprt(&self) -> bool {
        self.has("EPRT")
    }

    /// `MDTM` (read a file's modification time) is available.
    #[must_use]
    pub fn mdtm(&self) -> bool {
        self.has("MDTM")
    }

    /// `MFMT` (set a file's modification time) is available.
    #[must_use]
    pub fn mfmt(&self) -> bool {
        self.has("MFMT")
    }

    /// `SIZE` is available.
    #[must_use]
    pub fn size(&self) -> bool {
        self.has("SIZE")
    }

    /// `CLNT` (client identification) is accepted.
    #[must_use]
    pub fn clnt(&self) -> bool {
        self.has("CLNT")
    }

    /// `CCC` (clear the command channel after authenticating) is available.
    #[must_use]
    pub fn ccc(&self) -> bool {
        self.has("CCC")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reply::ReplyParser;

    fn reply(lines: &[&str]) -> Reply {
        let mut parser = ReplyParser::new();
        let mut result = None;
        for line in lines {
            result = parser.push_line(line.as_bytes()).unwrap();
        }
        result.expect("lines must form one complete reply")
    }

    fn glftpd_like() -> Features {
        Features::from_reply(&reply(&[
            "211- Extensions supported:",
            " AUTH TLS",
            " AUTH SSL",
            " PBSZ",
            " PROT",
            " CPSV",
            " SSCN",
            " MDTM",
            " SIZE",
            " REST STREAM",
            " SYST",
            " EPRT",
            " EPSV",
            " CEPR",
            " XDUPE",
            "211 End",
        ]))
    }

    #[test]
    fn scene_server_features() {
        let features = glftpd_like();
        assert!(features.auth_tls());
        assert!(features.auth_ssl());
        assert!(features.cpsv());
        assert!(features.sscn());
        assert!(features.xdupe());
        assert!(features.rest_stream());
        assert!(features.epsv() && features.eprt());
        assert!(features.mdtm() && features.size());
        assert!(!features.pret());
        assert!(!features.mlsd());
        assert!(!features.utf8());
        assert!(!features.mode_z());
    }

    #[test]
    fn repeated_feature_lines_are_merged() {
        assert_eq!(glftpd_like().parameters("AUTH"), Some("TLS SSL"));
    }

    #[test]
    fn auth_on_one_line_with_semicolons() {
        let features = Features::from_reply(&reply(&[
            "211-Features",
            " AUTH TLS;TLS-C;SSL;TLS-P;",
            "211 End",
        ]));
        assert!(features.auth_tls());
        assert!(features.auth_ssl());
    }

    #[test]
    fn names_and_parameters_are_case_insensitive() {
        let features = Features::from_reply(&reply(&[
            "211-Features",
            " rest stream",
            " Mode z",
            "211 End",
        ]));
        assert!(features.has("REST") && features.has("rest"));
        assert!(features.rest_stream());
        assert!(features.mode_z());
    }

    #[test]
    fn mlst_facts() {
        let features = Features::from_reply(&reply(&[
            "211-Features:",
            " MLST type*;size*;modify*;perm;UNIX.mode;unique;",
            "211 End",
        ]));
        assert!(features.mlsd());
        let facts = features.mlst_facts();
        let enabled: Vec<&str> = facts
            .iter()
            .filter(|f| f.enabled)
            .map(|f| f.name.as_str())
            .collect();
        let disabled: Vec<&str> = facts
            .iter()
            .filter(|f| !f.enabled)
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(enabled, ["type", "size", "modify"]);
        assert_eq!(disabled, ["perm", "unix.mode", "unique"]);
    }

    #[test]
    fn lines_without_leading_space_are_accepted() {
        let features = Features::from_reply(&reply(&["211-Features:", "PRET", "UTF8", "211 End"]));
        assert!(features.pret());
        assert!(features.utf8());
    }

    #[test]
    fn blank_lines_are_ignored() {
        let features =
            Features::from_reply(&reply(&["211-Features:", "", "   ", " SIZE", "211 End"]));
        assert_eq!(features.names().collect::<Vec<_>>(), ["SIZE"]);
    }

    #[test]
    fn no_feat_support_gives_an_empty_set() {
        assert!(Features::from_reply(&reply(&["500 'FEAT': command not understood"])).is_empty());
        assert!(Features::from_reply(&reply(&["502 Not implemented"])).is_empty());
        assert!(Features::from_reply(&reply(&["211 No features"])).is_empty());
    }

    #[test]
    fn multiline_error_reply_is_not_read_as_features() {
        let features = Features::from_reply(&reply(&["530-Please login", " SIZE", "530 first"]));
        assert!(features.is_empty());
    }

    #[test]
    fn has_parameter_does_not_match_substrings() {
        let features = Features::from_reply(&reply(&[
            "211-Features",
            " AUTH TLSX",
            " MODE ZLIB",
            "211 End",
        ]));
        assert!(!features.auth_tls());
        assert!(!features.mode_z());
    }
}
