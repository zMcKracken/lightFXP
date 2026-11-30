// SPDX-License-Identifier: GPL-3.0-or-later

//! Macros that declare groups of settings from one list of fields.
//!
//! Every setting is written once, with its type, its default and the FlashFXP
//! label it mirrors in its documentation. From that single list come the
//! struct, its `Default`, its (de)serialisation, the list of its key names
//! used to check coverage, and, for per-site options, the companion struct of
//! optional overrides with the code that applies them.

/// Declares a section of settings: a struct whose fields all have defaults.
macro_rules! section {
    (
        $(#[$meta:meta])*
        $name:ident {
            $( $(#[doc = $doc:expr])* $field:ident : $ty:ty = $default:expr ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(default)]
        pub struct $name {
            $( $(#[doc = $doc])* pub $field: $ty, )+
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $( $field: $default, )+ }
            }
        }

        impl $name {
            /// The names of the settings in this section, as they appear in files.
            pub const KEYS: &'static [&'static str] = &[ $( stringify!($field) ),+ ];

            /// Every setting of this section with its description and how
            /// it is edited, in the order of the file.
            #[must_use]
            pub fn described() -> Vec<$crate::describe::Described> {
                vec![
                    $(
                        $crate::describe::Described {
                            key: stringify!($field),
                            doc: concat!($($doc, "\n"),*),
                            kind: <$ty as $crate::describe::Describe>::kind(),
                        },
                    )+
                ]
            }
        }
    };
}

/// Declares a section whose settings can be overridden per group and per
/// site: the section itself plus a struct of optional overrides.
macro_rules! inheritable {
    (
        $(#[$meta:meta])*
        $name:ident,
        $(#[$overrides_meta:meta])*
        $overrides:ident {
            $( $(#[doc = $doc:expr])* $field:ident : $ty:ty = $default:expr ),+ $(,)?
        }
    ) => {
        section! {
            $(#[$meta])*
            $name {
                $( $(#[doc = $doc])* $field : $ty = $default ),+
            }
        }

        $(#[$overrides_meta])*
        #[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(default)]
        pub struct $overrides {
            $(
                $(#[doc = $doc])*
                #[serde(skip_serializing_if = "Option::is_none")]
                pub $field: Option<$ty>,
            )+
        }

        impl $overrides {
            /// Replaces in `target` every setting this set of overrides defines.
            pub fn apply_to(&self, target: &mut $name) {
                $(
                    if let Some(value) = &self.$field {
                        target.$field.clone_from(value);
                    }
                )+
            }

            /// Whether nothing is overridden.
            #[must_use]
            pub fn is_empty(&self) -> bool {
                true $( && self.$field.is_none() )+
            }

            /// The names of the settings that are overridden.
            #[must_use]
            pub fn overridden(&self) -> Vec<&'static str> {
                let mut names = Vec::new();
                $(
                    if self.$field.is_some() {
                        names.push(stringify!($field));
                    }
                )+
                names
            }
        }
    };
}
