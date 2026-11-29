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
            $( $(#[$field_meta:meta])* $field:ident : $ty:ty = $default:expr ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[allow(clippy::struct_excessive_bools, reason = "each flag is an independent option")]
        #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(default)]
        pub struct $name {
            $( $(#[$field_meta])* pub $field: $ty, )+
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $( $field: $default, )+ }
            }
        }

        impl $name {
            /// The names of the settings in this section, as they appear in files.
            pub const KEYS: &'static [&'static str] = &[ $( stringify!($field) ),+ ];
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
            $( $(#[$field_meta:meta])* $field:ident : $ty:ty = $default:expr ),+ $(,)?
        }
    ) => {
        section! {
            $(#[$meta])*
            $name {
                $( $(#[$field_meta])* $field : $ty = $default ),+
            }
        }

        $(#[$overrides_meta])*
        #[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(default)]
        pub struct $overrides {
            $(
                $(#[$field_meta])*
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
