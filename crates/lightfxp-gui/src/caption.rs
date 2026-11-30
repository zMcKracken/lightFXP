// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Taskbar Caption": what the window is called while files are
//! moving, written by the person as a text with variables in it.

/// What the variables of a caption stand for at a given moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// `%f`: how many files wait in the queue.
    pub files: usize,
    /// `%d`: how many folders wait in the queue.
    pub folders: usize,
    /// `%s`: the speed of the transfer, already written out.
    pub speed: String,
    /// `%p`: how far the file is, as a percentage.
    pub progress: String,
    /// `%n`: the name of the file.
    pub name: String,
    /// `%te`: seconds since the queue started.
    pub elapsed: Option<u64>,
    /// `%tr`: seconds the file still needs, when that can be told.
    pub remaining: Option<u64>,
    /// `%ttr`: seconds the queue still needs, when that can be told.
    pub queue_remaining: Option<u64>,
    /// `%site`: the site the file goes to or comes from.
    pub site: String,
    /// `%fsite`: the site it comes from.
    pub from_site: String,
    /// `%tsite`: the site it goes to.
    pub to_site: String,
}

/// A number of seconds as `M:SS`, or `H:MM:SS` from an hour on. What
/// cannot be told is two dashes.
#[must_use]
pub fn duration(seconds: Option<u64>) -> String {
    match seconds {
        None => "--:--".to_owned(),
        Some(seconds) if seconds >= 3600 => format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        ),
        Some(seconds) => format!("{}:{:02}", seconds / 60, seconds % 60),
    }
}

/// Writes a caption out: every variable becomes what it stands for, the
/// longest name that fits being the one meant (`%site` is not `%s` followed
/// by `ite`). A percent sign that begins no variable stays as it is.
#[must_use]
pub fn fill(template: &str, facts: &Facts) -> String {
    let variables: [(&str, String); 11] = [
        ("%tsite", facts.to_site.clone()),
        ("%fsite", facts.from_site.clone()),
        ("%site", facts.site.clone()),
        ("%ttr", duration(facts.queue_remaining)),
        ("%tr", duration(facts.remaining)),
        ("%te", duration(facts.elapsed)),
        ("%s", facts.speed.clone()),
        ("%p", facts.progress.clone()),
        ("%n", facts.name.clone()),
        ("%f", facts.files.to_string()),
        ("%d", facts.folders.to_string()),
    ];
    let mut out = String::with_capacity(template.len() + 32);
    let mut rest = template;
    while let Some(at) = rest.find('%') {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        // Longest first, as listed.
        if let Some((name, value)) = variables.iter().find(|(name, _)| from.starts_with(name)) {
            out.push_str(value);
            rest = from.get(name.len()..).unwrap_or_default();
        } else {
            out.push('%');
            rest = from.get(1..).unwrap_or_default();
        }
    }
    out.push_str(rest);
    // Variables that stand for nothing leave gaps: one space is enough.
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            files: 12,
            folders: 2,
            speed: "1.50 MB/s".to_owned(),
            progress: "40%".to_owned(),
            name: "demo.r00".to_owned(),
            elapsed: Some(75),
            remaining: Some(9),
            queue_remaining: Some(3725),
            site: "glftpd-one".to_owned(),
            from_site: "glftpd-one".to_owned(),
            to_site: "glftpd-two".to_owned(),
        }
    }

    #[test]
    fn seconds_are_written_as_a_clock() {
        assert_eq!(duration(Some(0)), "0:00");
        assert_eq!(duration(Some(9)), "0:09");
        assert_eq!(duration(Some(75)), "1:15");
        assert_eq!(duration(Some(3599)), "59:59");
        assert_eq!(duration(Some(3600)), "1:00:00");
        assert_eq!(duration(Some(3725)), "1:02:05");
        assert_eq!(duration(None), "--:--");
    }

    #[test]
    fn the_captions_of_flashfxp_are_written_out() {
        // The two FlashFXP starts with.
        assert_eq!(
            fill("LightFXP %s %ttr %p %n", &facts()),
            "LightFXP 1.50 MB/s 1:02:05 40% demo.r00"
        );
        assert_eq!(
            fill("LightFXP %ttr %te %n", &facts()),
            "LightFXP 1:02:05 1:15 demo.r00"
        );
        // Every variable, and the longest name that fits is the one meant.
        assert_eq!(
            fill("%f/%d %site %fsite>%tsite %tr", &facts()),
            "12/2 glftpd-one glftpd-one>glftpd-two 0:09"
        );
        assert_eq!(fill("%sx %px", &facts()), "1.50 MB/sx 40%x");
    }

    #[test]
    fn what_is_not_a_variable_stays_and_what_is_unknown_leaves_no_gap() {
        assert_eq!(fill("100% done %x %", &facts()), "100% done %x %");
        assert_eq!(fill("", &facts()), "");
        assert_eq!(fill("no variables", &facts()), "no variables");
        let unknown = Facts::default();
        assert_eq!(
            fill("LightFXP %s %ttr %p %n", &unknown),
            "LightFXP --:--",
            "nothing known: no run of spaces"
        );
        assert_eq!(fill("%site  -  %n", &unknown), "-");
    }
}
