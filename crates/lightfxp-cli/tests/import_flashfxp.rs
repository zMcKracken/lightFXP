// SPDX-License-Identifier: GPL-3.0-or-later

//! `lightfxp import flashfxp`, run as a program on a FlashFXP data folder
//! made for the purpose with invented data.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "this whole file is test code; a failure should panic"
)]

use std::path::Path;
use std::process::{Command, Output};

use lightfxp_config::vault::KdfParameters;
use lightfxp_config::{Store, Vault};
use lightfxp_import::password;

const QUICK: KdfParameters = KdfParameters {
    memory_kib: 8192,
    passes: 1,
    lanes: 1,
};
const SITE_PASSWORD: &str = "Tr0ub4dor&3";

/// Runs the program with a data folder of its own, so that nothing of the
/// person running the tests is read or written.
fn lightfxp(data: &Path, arguments: &[&str], master: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lightfxp"));
    command
        .args(arguments)
        .env("LIGHTFXP_HOME", data)
        .env_remove("LIGHTFXP_MASTER_PASSWORD");
    if let Some(master) = master {
        command.env("LIGHTFXP_MASTER_PASSWORD", master);
    }
    command.output().expect("the program runs")
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn flashfxp_folder(folder: &Path) {
    let pass = password::encode(SITE_PASSWORD, 0x33);
    std::fs::write(
        folder.join("Sites.dat"),
        format!(
            "[Scene\u{3}one]\r\nIP=one.example.org\r\nport=1337\r\nuser=tester\r\npass={pass}\r\nSSL=1\r\n\
             [Open]\r\nIP=open.example.org\r\nport=21\r\nuser=anonymous\r\n"
        ),
    )
    .unwrap();
    std::fs::write(
        folder.join("Quick.dat"),
        "[q]\r\nIP=quick.example.org\r\nport=21\r\nuser=guest\r\n",
    )
    .unwrap();
    let line = [
        "0",
        "0",
        "-",
        "\u{2}Scene\u{3}one",
        "C:\\up\\a.bin",
        "/in/a.bin",
        "5",
    ]
    .join("\u{1}");
    std::fs::write(folder.join("night.fqf"), line).unwrap();
}

#[test]
fn a_flashfxp_folder_is_looked_at_then_imported_with_and_without_a_vault() {
    let from = tempfile::tempdir().unwrap();
    flashfxp_folder(from.path());
    let from_text = from.path().to_str().unwrap();

    // Looking only: everything is listed, nothing is written.
    let data = tempfile::tempdir().unwrap();
    let output = lightfxp(
        data.path(),
        &["import", "flashfxp", from_text, "--dry-run"],
        None,
    );
    let said = text(&output);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("Found 2 sites (1 with a password), 1 quick connections, 1 queues."));
    assert!(said.contains("Scene / one") && said.contains("one.example.org:1337"));
    assert!(
        said.contains("SSL (1)"),
        "what is not understood is named: {said}"
    );
    assert!(said.contains("Nothing was written"));
    assert!(!said.contains(SITE_PASSWORD), "no password is ever printed");
    assert!(!data.path().join("sites.toml").exists());

    // Without a vault: the sites come over, the passwords do not, and that is said.
    let output = lightfxp(data.path(), &["import", "flashfxp", from_text], None);
    let said = text(&output);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("Imported 2 sites and 1 quick connections."));
    assert!(said.contains("1 passwords were NOT imported"), "{said}");
    assert!(!said.contains(SITE_PASSWORD));
    let store = Store::at(data.path());
    let book = store.load_sites().unwrap();
    let one = book.sites.iter().find(|site| site.name == "one").unwrap();
    assert_eq!(one.group, ["Scene"]);
    assert_eq!(one.endpoints(), [("one.example.org".to_owned(), 1337)]);
    assert_eq!(book.quick_connect.len(), 1);
    let on_disk = std::fs::read_to_string(data.path().join("sites.toml")).unwrap();
    assert!(
        !on_disk.contains(SITE_PASSWORD),
        "the sites file holds no password"
    );
    // The queue, tied to the imported site.
    let queue = std::fs::read_to_string(data.path().join("queues/night.queue.toml")).unwrap();
    assert!(
        queue.contains(&one.id) && queue.contains("/in/a.bin"),
        "{queue}"
    );

    // Again: nothing is replaced, and the sites that are there are named.
    let output = lightfxp(data.path(), &["import", "flashfxp", from_text], None);
    let said = text(&output);
    assert!(said.contains("Imported 0 sites"), "{said}");
    assert!(said.contains("left out  Scene / one"), "{said}");
    assert_eq!(Store::at(data.path()).load_sites().unwrap().sites.len(), 2);

    // With a vault and its master password: the password is in the vault.
    let data = tempfile::tempdir().unwrap();
    let store = Store::at(data.path());
    store
        .save_vault(&Vault::create_with("master", QUICK).unwrap())
        .unwrap();
    let output = lightfxp(
        data.path(),
        &["import", "flashfxp", from_text],
        Some("master"),
    );
    let said = text(&output);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("1 passwords are now in the vault."), "{said}");
    assert!(!said.contains(SITE_PASSWORD));
    let book = store.load_sites().unwrap();
    let one = book.sites.iter().find(|site| site.name == "one").unwrap();
    let vault = store.open_vault("master").unwrap();
    assert_eq!(vault.get(&one.password_key()), Some(SITE_PASSWORD));

    // A wrong master password stops before anything about passwords is done.
    let data = tempfile::tempdir().unwrap();
    Store::at(data.path())
        .save_vault(&Vault::create_with("master", QUICK).unwrap())
        .unwrap();
    let output = lightfxp(
        data.path(),
        &["import", "flashfxp", from_text],
        Some("wrong"),
    );
    assert!(!output.status.success());
    assert!(text(&output).contains("vault"), "{}", text(&output));
}

#[test]
fn what_is_not_a_flashfxp_folder_is_said() {
    let data = tempfile::tempdir().unwrap();
    let empty = tempfile::tempdir().unwrap();
    let output = lightfxp(
        data.path(),
        &["import", "flashfxp", empty.path().to_str().unwrap()],
        None,
    );
    assert!(!output.status.success());
    assert!(
        text(&output).contains("holds no FlashFXP data"),
        "{}",
        text(&output)
    );
    let output = lightfxp(
        data.path(),
        &["import", "flashfxp", "/no/such/folder"],
        None,
    );
    assert!(!output.status.success());
    assert!(!data.path().join("sites.toml").exists());
}
