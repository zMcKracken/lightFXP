# Contributing

## Before you open a merge request

All of these must pass; the pipeline runs the same commands.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask i18n-check
cargo deny check
```

## Rules of the codebase

- **No `unsafe`.** The workspace forbids it. If something seems to need it, find a maintained crate that encapsulates it.
- **Server input is hostile.** Code that parses anything received from the network returns an error on bad input. It does not `unwrap`, `expect`, index or panic; the lints enforce this outside tests.
- **Secrets never reach logs.** Passwords and key material are wrapped in secret types and masked in the status log.
- **Options are typed configuration keys.** A setting never lives only in a widget. Add it to the configuration model first, then expose it.
- **Server quirks are data.** Put behaviour that depends on the server software in the server profile table, not in scattered conditionals.
- **New dependencies** need a GPLv3-compatible licence and a reason. `cargo deny check` must stay green.

## Translations

English (`locales/en`) is the source. Add a message there first, then to every other locale; `cargo xtask i18n-check` fails if any locale is missing a message or has one English lacks.

## Language

Code, comments, commit messages and user documentation are in English. The planning notes in `logs/` are in Italian.

## Licence

Contributions are accepted under GPL-3.0-or-later. Every source file starts with `// SPDX-License-Identifier: GPL-3.0-or-later`.

## Building needs OpenSSL

Sites marked as legacy (TLS 1.0 and 1.1, old cipher suites) are reached through OpenSSL, in the
crate `lightfxp-legacy-tls`. Building the workspace therefore needs OpenSSL's development files
(`libssl-dev` on Debian and Ubuntu, `openssl-devel` on Fedora, `openssl` from Homebrew on macOS).
Where they are not to be had:

- `cargo build -p lightfxp-gui --features lightfxp-gui/vendored-openssl,lightfxp-cli/vendored-openssl` builds OpenSSL from source
  (needs Perl and a C compiler);
- `cargo build -p lightfxp-gui --no-default-features` leaves the legacy backend out. Legacy sites
  are then refused with an explanation; everything else works.

That crate is also the only one allowed to contain `unsafe`: one call, resuming a TLS session,
which OpenSSL's bindings mark unsafe. The reason it is sound is written beside it.

## Packages

`cargo xtask package windows` makes a setup program for 64-bit Windows in `target/package/`. It needs only Docker: the MinGW-w64 compiler and NSIS are in an image it builds, and nothing is installed on your system. The installer puts the program under the current user's account and asks for no administrator rights.

`cargo xtask package mac` makes `LightFXP.app` inside a `.dmg` for the processor of the Mac it runs on. It has to be run on macOS, with Rust installed: `iconutil`, `codesign` and `hdiutil` come with the system.

Neither package is signed by a publisher. Windows SmartScreen and macOS Gatekeeper will ask before the first start; on a Mac, right-click the application and choose Open. The macOS bundle carries an ad hoc seal, which is not a signature of anyone but is what Apple's processors require of every program.

