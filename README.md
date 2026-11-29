<p align="center"><img src="assets/logo.svg" alt="LightFXP" width="420"></p>

# LightFXP

A cross-platform FTP, FTPS and SFTP client with site-to-site (FXP) transfers, written in Rust. It aims to offer every option of the Windows client FlashFXP on Windows, macOS and Linux, with glftpd as the first compatibility target.

**Status: early development.** Nothing here transfers a file yet. The workspace, the tooling and the plan are in place; the protocol engine comes next.

## Goals

- FTP and FTPS (explicit and implicit TLS), SFTP.
- FXP between FTP servers, including TLS-protected FXP with `SSCN` and `CPSV`.
- The options scene-style servers need: `STAT -l` listings, `PRET`, XDUPE, ident, bouncers, proxies, custom commands.
- A transfer queue with file-exist rules, skiplists, retries and resume.
- A graphical client in six languages (English, Italian, Spanish, Russian, German, French) and a headless command-line client sharing the same engine.
- Import of sites, queues and custom commands from an existing FlashFXP installation.

## Security posture

- TLS 1.2 and 1.3 through rustls by default. An OpenSSL backend exists only for sites explicitly flagged as legacy.
- No `unsafe` code in this workspace (`#![forbid(unsafe_code)]`).
- Credentials live in a vault encrypted with a master password, never in the site list.
- Everything a server sends is treated as hostile input: parsers are property-tested and fuzzed.
- Dependencies are checked against RustSec advisories and a GPLv3-compatible licence allow-list on every pipeline.

## Layout

| Path | Contents |
|------|----------|
| `crates/lightfxp-proto` | Pure FTP protocol: reply, `FEAT` and listing parsers |
| `crates/lightfxp-net` | Connections: DNS, proxies, TLS backends, ident, rate limiting |
| `crates/lightfxp-ftp` | FTP/FTPS session |
| `crates/lightfxp-sftp` | SFTP session |
| `crates/lightfxp-vfs` | Filesystem abstraction over local, FTP and SFTP |
| `crates/lightfxp-engine` | Queue, rules, FXP orchestration, relay |
| `crates/lightfxp-config` | Settings, sites, secrets vault |
| `crates/lightfxp-import` | FlashFXP importers |
| `crates/lightfxp-cli` | `lightfxp`, the headless client |
| `crates/lightfxp-gui` | `lightfxp-gui`, the graphical client |
| `locales/` | Fluent translations |
| `assets/` | Icon and wordmark sources, with `render.sh` to regenerate the PNGs |
| `xtask/` | Developer tasks |
| `logs/` | Project plan and decisions (in Italian) |

## Building

Requires the Rust toolchain pinned in `rust-toolchain.toml`; `rustup` installs it automatically.

```sh
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask i18n-check
cargo deny check        # needs cargo-deny
```

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).

LightFXP is an independent project. It is not affiliated with or endorsed by the makers of FlashFXP.
