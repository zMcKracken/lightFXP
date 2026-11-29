// SPDX-License-Identifier: GPL-3.0-or-later

//! Custom commands: FlashFXP's "Edit Commands" (F7) and what their text means.
//!
//! A command is one or more lines sent to the server, with tokens that stand
//! for the selected item, the current path, something the user is asked, and
//! so on:
//!
//! ```text
//! SITE NUKE %f %d[Multiplier] %d[Reason]
//! { RNFR %f / RNTO $lowercase(%f) }
//! ```
//!
//! | Token          | Stands for                                        |
//! |----------------|---------------------------------------------------|
//! | `%f`           | the selected item's name                          |
//! | `%n`, `%e`     | that name without its extension; the extension    |
//! | `%o`, `%g`     | the selected item's owner; its group              |
//! | `%p`           | the current path                                  |
//! | `%c`           | the clipboard's text                              |
//! | `%d[caption]`  | text the user is asked for, under that caption    |
//! | `%[n]`         | the answer to the n-th `%d` again                 |
//! | `%b[caption]`  | the remote path of the bookmark of that caption   |
//! | `%%`           | a percent sign                                    |
//!
//! Functions: `$lowercase(..)`, `$uppercase(..)`, `$uplowcase(..)` (first
//! letter upper, the rest lower) and `$replace("text","old","new"[,1])`,
//! where the optional `1` ignores case.
//!
//! A command that names the selected item runs once for each selected item.
//! `{ a / b }` keeps commands that belong together, such as `RNFR` and
//! `RNTO`, side by side for every item.
//!
//! The text is parsed before anything is substituted, so a file name that
//! happens to contain `%p` or `$uppercase(` is sent as it is: names come from
//! servers and must not be able to rewrite the command.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The layout version of the commands file.
pub const COMMANDS_SCHEMA_VERSION: u32 = 1;

section! {
    /// One custom command.
    CustomCommand {
        /// What the Commands menu shows.
        name: String = String::new(),
        /// The command text: one or more lines, with tokens.
        command: String = String::new(),
        /// FlashFXP "Shortcut Key", such as `Ctrl+Alt+N`. Empty for none.
        shortcut: String = String::new(),
        /// The submenu the command is under, outermost first. Empty for the top level.
        menu: Vec<String> = Vec::new(),
    }
}

/// Every custom command.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommandBook {
    /// The layout version of the file this was read from.
    pub schema: u32,
    /// The commands, in the order shown.
    pub commands: Vec<CustomCommand>,
}

impl CommandBook {
    /// An empty book.
    #[must_use]
    pub fn new() -> Self {
        Self {
            schema: COMMANDS_SCHEMA_VERSION,
            commands: Vec::new(),
        }
    }

    /// A starting set for glftpd sites, under a "glftpd" submenu: the
    /// counterpart of the command sets FlashFXP users download.
    #[must_use]
    pub fn glftpd() -> Vec<CustomCommand> {
        [
            ("Who is online", "SITE WHO"),
            ("Who is online, with addresses", "SITE SWHO"),
            ("User details", "SITE USER %d[User name]"),
            ("My statistics", "SITE STATS"),
            ("Site traffic", "SITE TRAFFIC"),
            ("Rules", "SITE RULES"),
            ("Newest directories", "SITE NEW %d[How many]"),
            ("Search directories", "SITE SEARCH %d[Search for]"),
            ("Search the dupe database", "SITE DUPE %d[Search for]"),
            ("Remove from the dupe database", "SITE UNDUPE %f"),
            ("Nuke", "SITE NUKE %f %d[Multiplier] %d[Reason]"),
            ("Unnuke", "SITE UNNUKE %f %d[Reason]"),
            ("Wipe", "SITE WIPE -r %f"),
            ("Change permissions", "SITE CHMOD %d[Mode, such as 755] %f"),
            ("Idle time", "SITE IDLE %d[Seconds]"),
            ("Day upload top", "SITE DAYUP"),
            ("Week upload top", "SITE WKUP"),
            ("Month upload top", "SITE MONTHUP"),
            ("All-time upload top", "SITE ALUP"),
            ("All-time download top", "SITE ALDN"),
            ("Group statistics", "SITE GSTATS"),
            ("Site commands", "SITE HELP"),
            ("Rename to lower case", "{ RNFR %f / RNTO $lowercase(%f) }"),
        ]
        .into_iter()
        .map(|(name, command)| CustomCommand {
            name: name.to_owned(),
            command: command.to_owned(),
            shortcut: String::new(),
            menu: vec!["glftpd".to_owned()],
        })
        .collect()
    }
}

/// A key combination for a command: modifiers and one character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// Ctrl is held.
    pub ctrl: bool,
    /// Alt is held.
    pub alt: bool,
    /// Shift is held.
    pub shift: bool,
    /// The key, as an upper-case letter or a digit.
    pub key: char,
}

impl Shortcut {
    /// Reads `Ctrl+Alt+N` and the like. FlashFXP allows Ctrl, Alt, Ctrl+Alt,
    /// Ctrl+Shift, Alt+Shift and Ctrl+Shift+Alt with one character: at least
    /// one of Ctrl and Alt, since Shift alone would just type the letter.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut shortcut = Self {
            ctrl: false,
            alt: false,
            shift: false,
            key: '\0',
        };
        for part in text.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" if !shortcut.ctrl => shortcut.ctrl = true,
                "alt" if !shortcut.alt => shortcut.alt = true,
                "shift" if !shortcut.shift => shortcut.shift = true,
                _ => {
                    let mut characters = part.chars();
                    let key = characters.next().filter(char::is_ascii_alphanumeric)?;
                    if characters.next().is_some() || shortcut.key != '\0' {
                        return None;
                    }
                    shortcut.key = key.to_ascii_uppercase();
                }
            }
        }
        (shortcut.key != '\0' && (shortcut.ctrl || shortcut.alt)).then_some(shortcut)
    }
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (held, name) in [
            (self.ctrl, "Ctrl+"),
            (self.shift, "Shift+"),
            (self.alt, "Alt+"),
        ] {
            if held {
                f.write_str(name)?;
            }
        }
        write!(f, "{}", self.key)
    }
}

/// A selected entry of a file list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    /// Its name.
    pub name: String,
    /// Its owner, when the listing says.
    pub owner: String,
    /// Its group, when the listing says.
    pub group: String,
}

/// What a command can refer to when it runs.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// The selected entries.
    pub items: Vec<Item>,
    /// The current path.
    pub path: String,
    /// The clipboard's text.
    pub clipboard: String,
    /// The answers to the command's questions, in order: see [`questions`].
    pub answers: Vec<String>,
    /// The site's bookmarks: caption to remote path.
    pub bookmarks: BTreeMap<String, String>,
}

/// One thing a command does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Send this line to the server.
    Send(String),
    /// `Delay`: wait.
    Delay(Duration),
    /// `List`: list the current directory again, with these parameters.
    List(String),
    /// `Compare`: compare the two panes.
    Compare,
    /// `&window`: show what follows in a text window of this title.
    Window(String),
    /// `&list`: list with these parameters into the text window.
    ListToWindow(String),
    /// `&cd`: change to this directory.
    ChangeDirectory(String),
    /// `&switch`: act on the other pane from here on.
    Switch,
}

/// Why a command cannot run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommandError {
    /// The command names the selected item and nothing is selected.
    #[error("this command works on the selected items, and nothing is selected")]
    NothingSelected,
    /// A question has no answer.
    #[error("the command asks {asked} questions and got {answered} answers")]
    MissingAnswer {
        /// How many questions the command asks, or the number it refers to.
        asked: usize,
        /// How many answers were given.
        answered: usize,
    },
    /// The command names a bookmark the site does not have.
    #[error("the site has no bookmark called `{0}`")]
    UnknownBookmark(String),
    /// The result would not be a line: it contains a line break.
    #[error("the command would send a line break inside a line")]
    LineBreak,
}

/// A piece of a parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Text(String),
    Name,
    Stem,
    Extension,
    Owner,
    Group,
    Path,
    Clipboard,
    /// `%d[caption]`: the index of the question among the command's questions.
    Ask(usize),
    /// `%[n]`: the n-th answer again, counted from one.
    Answer(usize),
    Bookmark(String),
    Call(Function, Vec<Vec<Node>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Function {
    Lower,
    Upper,
    UpLow,
    Replace,
}

struct Parser<'a> {
    rest: &'a str,
    questions: &'a mut Vec<String>,
}

impl Parser<'_> {
    /// Parses up to one of `stops` at this nesting level, or the end.
    fn sequence(&mut self, stops: &[char]) -> Vec<Node> {
        let mut nodes = Vec::new();
        let mut text = String::new();
        while let Some(next) = self.rest.chars().next() {
            if stops.contains(&next) {
                break;
            }
            let parsed = match next {
                '%' => self.token(),
                '$' => self.call(),
                _ => None,
            };
            if let Some(node) = parsed {
                if !text.is_empty() {
                    nodes.push(Node::Text(std::mem::take(&mut text)));
                }
                nodes.push(node);
            } else {
                // Not a token after all: the character stands for itself.
                text.push(next);
                self.rest = self.rest.get(next.len_utf8()..).unwrap_or("");
            }
        }
        if !text.is_empty() {
            nodes.push(Node::Text(text));
        }
        nodes
    }

    fn take(&mut self, prefix: &str) -> bool {
        match self.rest.strip_prefix(prefix) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// `[caption]` or `["caption"]`, with the brackets.
    fn bracketed(&mut self) -> Option<String> {
        let inside = self.rest.strip_prefix('[')?;
        let (caption, rest) = inside.split_once(']')?;
        self.rest = rest;
        let caption = caption.trim();
        let unquoted = caption
            .strip_prefix('"')
            .and_then(|caption| caption.strip_suffix('"'))
            .unwrap_or(caption);
        Some(unquoted.to_owned())
    }

    fn token(&mut self) -> Option<Node> {
        let before = self.rest;
        let after = self.rest.strip_prefix('%')?;
        let simple = [
            ("%", Node::Text("%".to_owned())),
            ("f", Node::Name),
            ("n", Node::Stem),
            ("e", Node::Extension),
            ("o", Node::Owner),
            ("g", Node::Group),
            ("p", Node::Path),
            ("c", Node::Clipboard),
        ];
        self.rest = after;
        let node = if after.starts_with('[') {
            self.bracketed()
                .and_then(|number| number.parse::<usize>().ok())
                .filter(|number| *number > 0)
                .map(Node::Answer)
        } else if self.take("d") {
            self.bracketed().map(|caption| {
                self.questions.push(caption);
                Node::Ask(self.questions.len() - 1)
            })
        } else if self.take("b") {
            self.bracketed().map(Node::Bookmark)
        } else {
            simple
                .into_iter()
                .find_map(|(letter, node)| self.take(letter).then_some(node))
        };
        if node.is_none() {
            self.rest = before;
        }
        node
    }

    fn call(&mut self) -> Option<Node> {
        let before = self.rest;
        let functions = [
            ("$lowercase(", Function::Lower),
            ("$uppercase(", Function::Upper),
            ("$uplowcase(", Function::UpLow),
            ("$replace(", Function::Replace),
        ];
        let function = functions.into_iter().find_map(|(prefix, function)| {
            let head = self.rest.get(..prefix.len())?;
            head.eq_ignore_ascii_case(prefix).then(|| {
                self.rest = self.rest.get(prefix.len()..).unwrap_or("");
                function
            })
        })?;
        let questions_before = self.questions.len();
        let mut arguments = Vec::new();
        loop {
            self.rest = self.rest.trim_start();
            let argument = if self.take("\"") {
                let argument = self.sequence(&['"']);
                if !self.take("\"") {
                    break;
                }
                self.rest = self.rest.trim_start();
                argument
            } else {
                self.sequence(&[',', ')'])
            };
            arguments.push(argument);
            if self.take(")") {
                let wanted = match function {
                    Function::Replace => 3..=4,
                    _ => 1..=1,
                };
                if wanted.contains(&arguments.len()) {
                    return Some(Node::Call(function, arguments));
                }
                break;
            }
            if !self.take(",") {
                break;
            }
        }
        // Not a well-formed call: it is sent as written.
        self.rest = before;
        self.questions.truncate(questions_before);
        None
    }
}

fn parse<'a>(line: &'a str, questions: &'a mut Vec<String>) -> Vec<Node> {
    Parser {
        rest: line,
        questions,
    }
    .sequence(&[])
}

fn names_an_item(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Name | Node::Stem | Node::Extension | Node::Owner | Node::Group => true,
        Node::Call(_, arguments) => arguments.iter().any(|argument| names_an_item(argument)),
        _ => false,
    })
}

/// A name without its extension, and the extension without its dot. A dot
/// at the very start makes a hidden file, not an extension.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, extension),
        _ => (name, ""),
    }
}

fn first_upper(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(characters.flat_map(char::to_lowercase))
            .collect()
    })
}

/// Replaces every `old` in `text` with `new`, ignoring case when asked.
fn replace(text: &str, old: &str, new: &str, ignore_case: bool) -> String {
    if old.is_empty() {
        return text.to_owned();
    }
    if !ignore_case {
        return text.replace(old, new);
    }
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    'scan: while !rest.is_empty() {
        // Compare character by character so that offsets stay on boundaries.
        let mut candidate = rest.chars();
        let matches = old.chars().all(|wanted| {
            candidate
                .next()
                .is_some_and(|found| found.to_lowercase().eq(wanted.to_lowercase()))
        });
        if matches {
            result.push_str(new);
            rest = candidate.as_str();
            continue 'scan;
        }
        let mut characters = rest.chars();
        if let Some(character) = characters.next() {
            result.push(character);
        }
        rest = characters.as_str();
    }
    result
}

fn render(nodes: &[Node], item: Option<&Item>, context: &Context) -> Result<String, CommandError> {
    let mut line = String::new();
    for node in nodes {
        let item = || item.ok_or(CommandError::NothingSelected);
        match node {
            Node::Text(text) => line.push_str(text),
            Node::Name => line.push_str(&item()?.name),
            Node::Stem => line.push_str(split_extension(&item()?.name).0),
            Node::Extension => line.push_str(split_extension(&item()?.name).1),
            Node::Owner => line.push_str(&item()?.owner),
            Node::Group => line.push_str(&item()?.group),
            Node::Path => line.push_str(&context.path),
            Node::Clipboard => line.push_str(&context.clipboard),
            Node::Ask(index) => line.push_str(context.answers.get(*index).ok_or(
                CommandError::MissingAnswer {
                    asked: index + 1,
                    answered: context.answers.len(),
                },
            )?),
            Node::Answer(number) => line.push_str(context.answers.get(number - 1).ok_or(
                CommandError::MissingAnswer {
                    asked: *number,
                    answered: context.answers.len(),
                },
            )?),
            Node::Bookmark(caption) => line.push_str(
                context
                    .bookmarks
                    .get(caption)
                    .ok_or_else(|| CommandError::UnknownBookmark(caption.clone()))?,
            ),
            Node::Call(function, arguments) => {
                let values = arguments
                    .iter()
                    .map(|argument| render(argument, item().ok(), context))
                    .collect::<Result<Vec<_>, _>>()?;
                let value = |index: usize| values.get(index).map_or("", String::as_str);
                line.push_str(&match function {
                    Function::Lower => value(0).to_lowercase(),
                    Function::Upper => value(0).to_uppercase(),
                    Function::UpLow => first_upper(value(0)),
                    Function::Replace => {
                        replace(value(0), value(1), value(2), value(3).trim() == "1")
                    }
                });
            }
        }
    }
    if line.contains(['\r', '\n', '\0']) {
        return Err(CommandError::LineBreak);
    }
    Ok(line)
}

/// A command line, or the lines of a `{ a / b }` group.
fn groups(command: &str) -> Vec<Vec<&str>> {
    command
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            match line
                .strip_prefix('{')
                .and_then(|inside| inside.strip_suffix('}'))
            {
                // The separator is a slash with space around it: paths have none.
                Some(inside) => inside
                    .split(" / ")
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .collect(),
                None => vec![line],
            }
        })
        .collect()
}

/// The captions of what the command asks the user, in the order asked.
#[must_use]
pub fn questions(command: &str) -> Vec<String> {
    let mut questions = Vec::new();
    for line in groups(command).into_iter().flatten() {
        parse(line, &mut questions);
    }
    questions
}

/// Whether the command works on the selected items, and so needs a selection.
#[must_use]
pub fn needs_selection(command: &str) -> bool {
    let mut questions = Vec::new();
    groups(command)
        .into_iter()
        .flatten()
        .any(|line| names_an_item(&parse(line, &mut questions)))
}

fn step(line: String) -> Step {
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((&line, ""));
    let rest = rest.trim();
    match word.to_ascii_lowercase().as_str() {
        "&window" => Step::Window(rest.to_owned()),
        "&list" => Step::ListToWindow(rest.to_owned()),
        "&cd" => Step::ChangeDirectory(rest.to_owned()),
        "&switch" if rest.is_empty() => Step::Switch,
        "compare" if rest.is_empty() => Step::Compare,
        // `LIST` cannot be sent as it is: it needs a data connection.
        "list" => Step::List(rest.to_owned()),
        "delay" => match rest.parse::<f64>() {
            Ok(seconds) if seconds.is_finite() && (0.0..=86_400.0).contains(&seconds) => {
                Step::Delay(Duration::from_secs_f64(seconds))
            }
            _ => Step::Send(line),
        },
        _ => Step::Send(line),
    }
}

/// Works out what a command does, in order.
pub fn plan(command: &str, context: &Context) -> Result<Vec<Step>, CommandError> {
    let mut questions = Vec::new();
    let mut steps = Vec::new();
    for group in groups(command) {
        let parsed: Vec<Vec<Node>> = group
            .into_iter()
            .map(|line| parse(line, &mut questions))
            .collect();
        if parsed.iter().any(|nodes| names_an_item(nodes)) {
            if context.items.is_empty() {
                return Err(CommandError::NothingSelected);
            }
            for item in &context.items {
                for nodes in &parsed {
                    steps.push(step(render(nodes, Some(item), context)?));
                }
            }
        } else {
            for nodes in &parsed {
                steps.push(step(render(nodes, None, context)?));
            }
        }
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> Item {
        Item {
            name: name.to_owned(),
            owner: "alice".to_owned(),
            group: "staff".to_owned(),
        }
    }

    fn context(names: &[&str]) -> Context {
        Context {
            items: names.iter().map(|name| item(name)).collect(),
            path: "/site/incoming".to_owned(),
            clipboard: "copied text".to_owned(),
            answers: Vec::new(),
            bookmarks: BTreeMap::from([("Incoming".to_owned(), "/site/incoming".to_owned())]),
        }
    }

    fn sent(command: &str, context: &Context) -> Vec<String> {
        plan(command, context)
            .unwrap()
            .into_iter()
            .map(|step| match step {
                Step::Send(line) => line,
                other => panic!("not a line for the server: {other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_plain_command_is_sent_once_as_it_is() {
        assert_eq!(sent("SITE WHO", &context(&[])), ["SITE WHO"]);
        assert_eq!(
            sent("  SITE WHO  \n\n", &context(&["a", "b"])),
            ["SITE WHO"]
        );
        assert!(!needs_selection("SITE WHO"));
    }

    #[test]
    fn every_item_token() {
        let context = context(&["Release.Name.r01"]);
        assert_eq!(sent("X %f", &context), ["X Release.Name.r01"]);
        assert_eq!(sent("X %n", &context), ["X Release.Name"]);
        assert_eq!(sent("X %e", &context), ["X r01"]);
        assert_eq!(sent("X %o %g", &context), ["X alice staff"]);
        for command in ["%f", "%n", "%e", "%o", "%g"] {
            assert!(needs_selection(command), "{command}");
        }
        // A name without an extension, a hidden file, several dots.
        for (name, stem, extension) in [
            ("folder", "folder", ""),
            (".hidden", ".hidden", ""),
            (".hidden.txt", ".hidden", "txt"),
            ("archive.tar.gz", "archive.tar", "gz"),
            ("ends.", "ends", ""),
        ] {
            let context = self::context(&[name]);
            assert_eq!(
                sent("%n|%e", &context),
                [format!("{stem}|{extension}")],
                "{name}"
            );
        }
    }

    #[test]
    fn tokens_that_do_not_need_a_selection() {
        let context = context(&[]);
        assert_eq!(sent("CWD %p", &context), ["CWD /site/incoming"]);
        assert_eq!(sent("SITE MSG %c", &context), ["SITE MSG copied text"]);
        assert_eq!(sent("CWD %b[Incoming]", &context), ["CWD /site/incoming"]);
        assert_eq!(
            sent("CWD %b[\"Incoming\"]", &context),
            ["CWD /site/incoming"]
        );
        assert_eq!(
            sent("SITE MSG 100%% done", &context),
            ["SITE MSG 100% done"]
        );
        assert_eq!(
            plan("CWD %b[Nowhere]", &context).unwrap_err(),
            CommandError::UnknownBookmark("Nowhere".to_owned())
        );
    }

    #[test]
    fn a_command_on_items_runs_once_for_each() {
        let context = context(&["one", "two", "three"]);
        assert_eq!(
            sent("SITE UNDUPE %f", &context),
            ["SITE UNDUPE one", "SITE UNDUPE two", "SITE UNDUPE three"]
        );
        assert_eq!(
            plan("SITE UNDUPE %f", &self::context(&[])).unwrap_err(),
            CommandError::NothingSelected
        );
    }

    #[test]
    fn a_group_keeps_its_commands_together_for_each_item() {
        let context = context(&["ONE.TXT", "Two.txt"]);
        assert_eq!(
            sent("{ RNFR %f / RNTO $lowercase(%f) }", &context),
            [
                "RNFR ONE.TXT",
                "RNTO one.txt",
                "RNFR Two.txt",
                "RNTO two.txt"
            ]
        );
        // Without the braces each line goes through all the items in turn.
        assert_eq!(
            sent("RNFR %f\nRNTO $lowercase(%f)", &context),
            [
                "RNFR ONE.TXT",
                "RNFR Two.txt",
                "RNTO one.txt",
                "RNTO two.txt"
            ]
        );
        // A slash without spaces is part of a path, not a separator.
        assert_eq!(sent("{ CWD /a/b / PWD }", &context), ["CWD /a/b", "PWD"]);
    }

    #[test]
    fn questions_are_asked_in_order_and_can_be_repeated() {
        let command = "SITE NUKE %f %d[Multiplier] %d[\"Reason\"]\nSITE MSG nuked x%[1]: %[2]";
        assert_eq!(questions(command), ["Multiplier", "Reason"]);
        let mut context = context(&["bad.release"]);
        assert_eq!(
            plan(command, &context).unwrap_err(),
            CommandError::MissingAnswer {
                asked: 1,
                answered: 0
            }
        );
        context.answers = vec!["3".to_owned(), "it is bad".to_owned()];
        assert_eq!(
            sent(command, &context),
            [
                "SITE NUKE bad.release 3 it is bad",
                "SITE MSG nuked x3: it is bad"
            ]
        );
        assert_eq!(
            plan("X %[5]", &context).unwrap_err(),
            CommandError::MissingAnswer {
                asked: 5,
                answered: 2
            }
        );
        assert!(questions("SITE WHO").is_empty());
    }

    #[test]
    fn functions() {
        let context = context(&["mIxEd nAmE.TxT"]);
        assert_eq!(sent("$lowercase(%f)", &context), ["mixed name.txt"]);
        assert_eq!(sent("$uppercase(%f)", &context), ["MIXED NAME.TXT"]);
        assert_eq!(sent("$uplowcase(%f)", &context), ["Mixed name.txt"]);
        assert_eq!(
            sent("$UPPERCASE(%n).$lowercase(%e)", &context),
            ["MIXED NAME.txt"]
        );
        assert_eq!(
            sent("$replace(\"%f\",\" \",\"_\")", &context),
            ["mIxEd_nAmE.TxT"]
        );
        assert_eq!(
            sent("$replace(\"%f\",\"E\",\"3\")", &context),
            ["mIx3d nAm3.TxT"]
        );
        assert_eq!(
            sent("$replace(\"%f\",\"e\",\"3\",1)", &context),
            ["mIx3d nAm3.TxT"]
        );
        assert_eq!(
            sent("$replace(\"%f\",\"e\",\"3\",0)", &context),
            ["mIxEd nAmE.TxT"]
        );
        assert_eq!(
            sent("$replace(\"a,b\",\",\",\")\")", &context),
            ["a)b"],
            "quotes protect commas and brackets"
        );
        // Functions nest.
        assert_eq!(
            sent("$uppercase($replace(\"%f\",\" \",\".\"))", &context),
            ["MIXED.NAME.TXT"]
        );
        // An empty needle changes nothing rather than looping.
        assert_eq!(sent("$replace(\"abc\",\"\",\"x\")", &context), ["abc"]);
    }

    #[test]
    fn replacing_without_regard_to_case_handles_other_alphabets() {
        assert_eq!(replace("ПрИвЕт привет", "привет", "x", true), "x x");
        assert_eq!(replace("ПрИвЕт привет", "привет", "x", false), "ПрИвЕт x");
        assert_eq!(replace("aXbxc", "x", "", true), "abc");
        assert_eq!(replace("abc", "abcd", "x", true), "abc");
    }

    #[test]
    fn what_is_not_a_token_is_sent_as_written() {
        let context = context(&[]);
        for text in [
            "100% sure",
            "%z",
            "%",
            "ends with %",
            "%d without brackets",
            "%[zero]",
            "%[0]",
            "$unknown(x)",
            "$lowercase(unclosed",
            "$replace(\"too\",\"few\")",
            "$lowercase(a,b)",
            "price $5",
            "%b unclosed [",
        ] {
            assert_eq!(sent(text, &context), [text], "{text}");
        }
        assert!(questions("%d without brackets").is_empty());
        // A call that is not well formed is text, and tokens in text still count.
        assert_eq!(
            questions("$replace(\"%d[x]\",\"few\")"),
            ["x"],
            "asked once, not twice"
        );
    }

    #[test]
    fn names_from_a_server_cannot_rewrite_the_command() {
        // Every one of these would mean something if it were typed in a command.
        for hostile in [
            "%p",
            "%d[Password]",
            "$uppercase(x)",
            "%b[Incoming]",
            "a / DELE important",
            "} / DELE x {",
        ] {
            let context = context(&[hostile]);
            assert_eq!(sent("DELE %f", &context), [format!("DELE {hostile}")]);
            assert_eq!(
                sent("{ RNFR %f / RNTO $lowercase(%f) }", &context),
                [
                    format!("RNFR {hostile}"),
                    format!("RNTO {}", hostile.to_lowercase())
                ]
            );
            assert!(questions("DELE %f").is_empty());
        }
        // A line break in a name, an answer or the clipboard would smuggle in
        // a second command: the command is refused.
        for hostile in ["a\r\nDELE important", "a\nb", "a\rb", "a\0b"] {
            assert_eq!(
                plan("DELE %f", &context(&[hostile])).unwrap_err(),
                CommandError::LineBreak
            );
            let mut context = context(&[]);
            context.clipboard = hostile.to_owned();
            assert_eq!(
                plan("SITE MSG %c", &context).unwrap_err(),
                CommandError::LineBreak
            );
            context.answers = vec![hostile.to_owned()];
            assert_eq!(
                plan("SITE MSG %d[Text]", &context).unwrap_err(),
                CommandError::LineBreak
            );
        }
    }

    #[test]
    fn scripted_commands() {
        let context = context(&[]);
        let steps = plan(
            "Delay 2\ndelay 0.5\nList -la\nCompare\n&window Who is online\n&list -R\n&cd %p/sub\n&switch\nSITE WHO",
            &context,
        )
        .unwrap();
        assert_eq!(
            steps,
            [
                Step::Delay(Duration::from_secs(2)),
                Step::Delay(Duration::from_millis(500)),
                Step::List("-la".to_owned()),
                Step::Compare,
                Step::Window("Who is online".to_owned()),
                Step::ListToWindow("-R".to_owned()),
                Step::ChangeDirectory("/site/incoming/sub".to_owned()),
                Step::Switch,
                Step::Send("SITE WHO".to_owned()),
            ]
        );
        // Things that only look like scripted commands go to the server.
        for line in [
            "Delay soon",
            "Delay -1",
            "Delay inf",
            "Compare this",
            "&switch now",
            "DELAYED",
        ] {
            assert_eq!(
                plan(line, &context).unwrap(),
                [Step::Send(line.to_owned())],
                "{line}"
            );
        }
        assert_eq!(plan("LIST", &context).unwrap(), [Step::List(String::new())]);
    }

    #[test]
    fn shortcuts() {
        let parsed = |text: &str| Shortcut::parse(text).map(|shortcut| shortcut.to_string());
        assert_eq!(parsed("Ctrl+N").as_deref(), Some("Ctrl+N"));
        assert_eq!(parsed("alt + n").as_deref(), Some("Alt+N"));
        assert_eq!(parsed("ALT+CTRL+7").as_deref(), Some("Ctrl+Alt+7"));
        assert_eq!(parsed("Ctrl+Shift+k").as_deref(), Some("Ctrl+Shift+K"));
        assert_eq!(parsed("Alt+Shift+K").as_deref(), Some("Shift+Alt+K"));
        assert_eq!(
            parsed("Shift+Ctrl+Alt+K").as_deref(),
            Some("Ctrl+Shift+Alt+K")
        );
        for bad in [
            "",
            "N",
            "Shift+N",
            "Ctrl",
            "Ctrl+",
            "Ctrl+NN",
            "Ctrl+N+M",
            "Ctrl+Ctrl+N",
            "Ctrl+F12",
            "Super+N",
            "Ctrl+!",
        ] {
            assert_eq!(parsed(bad), None, "{bad}");
        }
        // Six combinations of modifiers are allowed, as in FlashFXP.
        let allowed = [
            (true, false, false),
            (false, true, false),
            (true, true, false),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ];
        for ctrl in [false, true] {
            for alt in [false, true] {
                for shift in [false, true] {
                    let text = format!(
                        "{}{}{}N",
                        if ctrl { "Ctrl+" } else { "" },
                        if alt { "Alt+" } else { "" },
                        if shift { "Shift+" } else { "" }
                    );
                    assert_eq!(
                        Shortcut::parse(&text).is_some(),
                        allowed.contains(&(ctrl, alt, shift)),
                        "{text}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_glftpd_set_is_well_formed() {
        let set = CommandBook::glftpd();
        assert!(set.len() > 20);
        let names: std::collections::BTreeSet<&str> =
            set.iter().map(|command| command.name.as_str()).collect();
        assert_eq!(names.len(), set.len(), "names are distinct");
        let mut context = context(&["Some.Release"]);
        context.answers = vec!["answer".to_owned(); 3];
        for command in &set {
            assert_eq!(command.menu, ["glftpd"]);
            assert!(questions(&command.command).len() <= 3, "{}", command.name);
            let steps = plan(&command.command, &context).unwrap();
            assert!(!steps.is_empty(), "{}", command.name);
            for step in steps {
                let Step::Send(line) = step else {
                    panic!("{}: {step:?}", command.name);
                };
                assert!(
                    !line.contains('%') && !line.contains('$'),
                    "{}: {line}",
                    command.name
                );
            }
        }
    }

    #[test]
    fn the_file_round_trips() {
        let mut book = CommandBook::new();
        book.commands = CommandBook::glftpd();
        book.commands.push(CustomCommand {
            name: "Multi".to_owned(),
            command: "SITE WHO\nSITE STATS".to_owned(),
            shortcut: "Ctrl+Alt+W".to_owned(),
            menu: Vec::new(),
        });
        let text = toml::to_string(&book).unwrap();
        assert_eq!(toml::from_str::<CommandBook>(&text).unwrap(), book);
        assert_eq!(
            toml::from_str::<CommandBook>("").unwrap(),
            CommandBook::default()
        );
    }
}
