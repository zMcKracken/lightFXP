// SPDX-License-Identifier: GPL-3.0-or-later

//! What each setting is, for whoever has to show it.
//!
//! The settings are plain typed fields. An interface that lets every one of
//! them be changed needs to know, for each, what to draw: a tick box, a
//! number, a line of text, a list, a choice among alternatives. The
//! [`section!`] macro records that next to each field, together with the
//! field's own description, which names the FlashFXP option it stands for.

use serde::Serialize;

/// How a setting is edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Yes or no.
    Toggle,
    /// A whole number from zero to `max`.
    Number {
        /// The largest value the setting can hold.
        max: u64,
    },
    /// A line of text.
    Text,
    /// Lines of text, in order.
    List,
    /// One of these alternatives, by the names they have in files.
    Choice(Vec<String>),
    /// Something with a structure of its own: a list of rules, of proxies,
    /// a size with a unit. Edited by a screen made for it, or as text.
    Other,
}

/// One setting of a section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    /// Its name in files.
    pub key: &'static str,
    /// Its description: the FlashFXP option it comes from, in quotes, and
    /// whatever else there is to say.
    pub doc: &'static str,
    /// How it is edited.
    pub kind: Kind,
}

impl Described {
    /// The label FlashFXP gives the option: the first quoted text of the
    /// description. Without one, the description's first sentence.
    #[must_use]
    pub fn label(&self) -> String {
        let doc = self.doc.trim();
        let quoted = doc
            .split_once('"')
            .and_then(|(_, rest)| rest.split_once('"'));
        match quoted {
            Some((label, _)) if !label.trim().is_empty() => label.trim().to_owned(),
            _ => doc
                .split(['.', ':', '\n'])
                .next()
                .unwrap_or(doc)
                .trim()
                .to_owned(),
        }
    }
}

/// A type a setting can have.
pub trait Describe {
    /// How a setting of this type is edited.
    fn kind() -> Kind;
}

impl Describe for bool {
    fn kind() -> Kind {
        Kind::Toggle
    }
}

impl Describe for String {
    fn kind() -> Kind {
        Kind::Text
    }
}

impl Describe for Vec<String> {
    fn kind() -> Kind {
        Kind::List
    }
}

macro_rules! numbers {
    ($($ty:ty),+) => {
        $(
            impl Describe for $ty {
                fn kind() -> Kind {
                    Kind::Number { max: u64::from(<$ty>::MAX) }
                }
            }
        )+
    };
}
numbers!(u8, u16, u32);

impl Describe for usize {
    fn kind() -> Kind {
        Kind::Number {
            max: u64::try_from(Self::MAX).unwrap_or(u64::MAX),
        }
    }
}

/// The name a plain alternative has in files.
pub(crate) fn name_in_files<T: Serialize>(alternative: &T) -> String {
    match toml::Value::try_from(alternative) {
        Ok(toml::Value::String(name)) => name,
        _ => String::new(),
    }
}

/// Declares types that are edited as a whole.
macro_rules! structured {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl $crate::describe::Describe for $ty {
                fn kind() -> $crate::describe::Kind {
                    $crate::describe::Kind::Other
                }
            }
        )+
    };
}

/// Declares enums whose alternatives carry no data, given all of them.
macro_rules! alternatives {
    ($($ty:ty => [$($variant:expr),+ $(,)?]),+ $(,)?) => {
        $(
            impl $crate::describe::Describe for $ty {
                fn kind() -> $crate::describe::Kind {
                    $crate::describe::Kind::Choice(
                        [$($variant),+]
                            .iter()
                            .map($crate::describe::name_in_files)
                            .collect(),
                    )
                }
            }
        )+
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_is_what_flashfxp_calls_the_option() {
        let described = |doc: &'static str| Described {
            key: "x",
            doc,
            kind: Kind::Toggle,
        };
        assert_eq!(
            described(" FlashFXP \"Enable Compression\": SSH's own zlib.").label(),
            "Enable Compression"
        );
        assert_eq!(described(" \"Ciphers\".").label(), "Ciphers");
        assert_eq!(
            described(" When `PRET` is sent. LightFXP extension.").label(),
            "When `PRET` is sent"
        );
        assert_eq!(
            described(" The MACs offered, in order").label(),
            "The MACs offered, in order"
        );
        assert_eq!(described(" \"\" nothing").label(), "\"\" nothing");
    }

    #[test]
    fn plain_types_say_how_they_are_edited() {
        assert_eq!(bool::kind(), Kind::Toggle);
        assert_eq!(String::kind(), Kind::Text);
        assert_eq!(<Vec<String>>::kind(), Kind::List);
        assert_eq!(u8::kind(), Kind::Number { max: 255 });
        assert_eq!(u16::kind(), Kind::Number { max: 65_535 });
    }
}
