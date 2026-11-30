// SPDX-License-Identifier: GPL-3.0-or-later

//! Prints every setting with the label FlashFXP gives it, in the form of
//! the interface's translation files: `cargo run -p lightfxp-config
//! --example dump_options`. A starting point for `locales/en/options.ftl`
//! when settings are added; what it prints is then read and corrected.

use std::collections::BTreeSet;

use lightfxp_config::{Kind, Settings};

fn main() {
    let mut names = BTreeSet::new();
    for section in Settings::sections() {
        println!("\n## {}", section.id);
        for setting in section.settings {
            println!("opt-{}-{} = {}", section.id, setting.key, setting.label());
            if let Kind::Choice(alternatives) = setting.kind {
                names.extend(alternatives);
            }
        }
    }
    println!("\n## The alternatives of settings that are a choice");
    for name in names {
        println!("choice-{name} = {name}");
    }
}
