<p align="center"><img src="assets/logo.svg" alt="LightFXP" width="420"></p>

# LightFXP

A cross-platform FTP, FTPS and SFTP client with site-to-site (FXP) transfers, written in Rust. It aims to offer every option of the Windows client FlashFXP on Windows, macOS and Linux, with glftpd as the first compatibility target.

**Status: early development.** The engine works from the command line, and the graphical client can connect, browse and transfer; much of its menu is still inert.

<p align="center"><img src="logs/screenshots/live-fxp-glftpd.png" alt="LightFXP between two glftpd servers" width="820"></p>

What works today, verified against real servers (glftpd, DrFTPD, ProFTPD, Pure-FTPd, vsftpd, OpenSSH) in the Docker lab under `lab/`:

- FTP and FTPS: explicit (`AUTH TLS`, `AUTH SSL`) and implicit, TLS 1.2 and 1.3, with TLS session resumption on data connections. Sites too old for that can be marked as legacy and are then reached with OpenSSL.
- SFTP: password, private key, SSH agent and keyboard-interactive logins; host keys trusted on first use, and a changed host key blocks the connection.
- Listings by `STAT -l`, `MLSD` or `LIST`; upload, download, resume in both directions; raw commands; `MODE Z` compression.
- Site-to-site (FXP) transfers, clear and TLS-protected with `SSCN` or `CPSV`, with the result verified on the receiving server. Between sites that cannot talk to each other (SFTP on either side, or by choice) the data is relayed through this computer.
- A transfer queue with folders, FlashFXP's file-exists rules, skip list, priorities, speed limits and retries; it survives a restart.
- Saved sites with groups and inherited options, passwords in an encrypted vault.
- SOCKS 4, 4a and 5, HTTP CONNECT and FTP proxies; IPv6; ident.

- Preferences and Site Manager screens that reach every option, in six languages; delete, rename and new folder from the panes; a raw command line.
- Import of FlashFXP's sites (with their passwords), quick connections and saved queues: `lightfxp import flashfxp <folder>` or Sites > Import Sites.

Not there yet: the key manager, dedicated editors for transfer rules and proxies, the rest of what FlashFXP stores (its per-site options, bookmarks, commands), packaged releases. Only Linux has been tested so far.

Run the graphical client with `cargo run -p lightfxp-gui` (add `--demo` for canned data, `--lang it` for another language).

## Packages

There are no published downloads yet. `cargo xtask package windows` builds a setup program for 64-bit Windows (it needs Docker and nothing else); `cargo xtask package mac`, run on a Mac, builds a `.dmg`; `cargo xtask package linux`, run on Arch Linux or a system made from it (it needs `makepkg`), builds a pacman package with the two programs, the entry in the applications menu and the icons, installed with `sudo pacman -U target/package/lightfxp-*.pkg.tar.zst`. None is signed, so Windows and macOS ask for confirmation at the first start. If the window does not open on some graphics driver, `lightfxp-gui --renderer vulkan` (or `gl`, `dx12`, `metal`) picks another way of drawing.

## Command line

```sh
lightfxp ls  ftpes://user:password@host:1337/site/incoming
lightfxp get ftpes://user@host/pub/file.bin            # password from $LIGHTFXP_PASSWORD
lightfxp put file.bin ftpes://user@host/incoming/
lightfxp fxp ftpes://user@one/a/file.bin ftpes://user@two/b/
lightfxp raw ftpes://user@host "SITE WHO"
lightfxp queue run saved.queue.toml --site box=sftp://user@host/ --key ~/.ssh/id_ed25519
```

`ftp://` is unencrypted, `ftpes://` is explicit TLS, `ftps://` is implicit TLS, `sftp://` is SFTP over SSH (in `queue run`). `-v` prints the dialogue with the servers. A server whose certificate is not trusted is refused with its SHA-256 fingerprint; pass `--trust <fingerprint>` to accept that certificate, or `--ca <file.pem>` to trust a private authority. An SFTP server whose host key is not known is refused the same way; pass `--host-key "<algorithm> <fingerprint>"` to accept it.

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

`cargo xtask check` runs all of the above. `cargo xtask lab test` starts the Docker lab, runs the tests that need real servers, and shuts it down.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).

LightFXP is an independent project. It is not affiliated with or endorsed by the makers of FlashFXP.
