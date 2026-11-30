# Test lab research notes

> Findings from building this lab on 2026-11-29: what each server supports, the exact command
> sequences that worked, and the observed site-to-site matrix. Written while the experiments ran;
> **section 10 is the final clean bring-up and supersedes earlier "not yet verified" remarks.**
> Captured output referenced below is in `reference/`. A summary in Italian is in `logs/05-laboratorio-docker.md`.

Date of research: 2026-11-29. Host used for checks: Linux x86_64, Docker 29.9.2, Compose 5.6.1.

Tag legend: `[V]` verified this session (source read or command run, reference given) · `[M]` from memory, unverified · `[?]` uncertain.

Scope (as updated during the task): FTP, FTPS explicit + implicit, FXP plain + TLS, one OpenSSH-based SFTP server, one deliberately legacy FTPS server. S3-compatible storage is out of scope and not covered.

> This file was written incrementally while the experiments ran. **Section 10 records the final clean bring-up and supersedes earlier "not yet verified" remarks where it says so.** Section order: 1 glftpd, 2 glftpd↔glftpd FXP, 3 ProFTPD/Pure-FTPd/vsftpd, 4 secure-FXP matrix (4.4/4.5 sit after section 6), 5 feature tables, 6 legacy/SFTP/DrFTPD, 7 other servers, 8 topology and bring-up, 9 gotchas and risks, 10 final verification.

---

## 1. glftpd (top priority)

### 1.1 Current version, download, licence

- Latest release is **glFTPd v2.17, dated 2026-10-20, built against OpenSSL 4.0.3**; beta line is v2.18-dev. `[V]` https://glftpd.io/ (fetched with curl, text read)
- Linux x64 download: `https://glftpd.io/files/glftpd-LNX-2.17_4.0.3_x64.tgz`, 12,621,834 bytes. `[V]` downloaded this session
- SHA512 published on the site matches the downloaded file: `34d3a83bcf2ef92ceab7be66d4286227b6e6c3df0c80ffee7a777c90063a2a4600ac60bf36644602eb3af80562a1eb583245d78f4741611d7e442a7d77e452bb`. `[V]` `sha512sum` on the download vs. glftpd.io page
- 2.17 is published for Linux x64 and FreeBSD x64 only. The last ARM/MIPS build is 2.16, the last Linux x86 (32-bit) build is 2.15. `[V]` glftpd.io download list. So the lab is **amd64 only** for glftpd at the current version; arm64 hosts would need emulation or 2.16.
- Tarball top-level directory is `glftpd-2.17-2.17-39d7523/`. `[V]` `tar -tzf`
- `bin/glftpd` is a dynamically linked x86-64 PIE that needs only `libc.so.6` (OpenSSL and zlib-ng are linked in statically). `[V]` `readelf -d bin/glftpd`. A `glftpd-full-static` and a `glftpd-full-dynamic` (needs `libssl.so.4`, `libcrypto.so.4`, `libz-ng.so.2`) are also shipped. `[V]` same
- **Licence**: the tarball contains a `LICENSE` file: "Redistribution and use in binary form is permitted provided that" (1) redistributions reproduce the copyright notice, conditions and disclaimer in documentation/other materials, and (2) advertising materials mentioning features carry the glFTPd acknowledgement. Copyright line reads 1997-2004. `[V]` `LICENSE` in the 2.17 tarball. The website itself states no licence terms, only "© 1997-2026 Team glFTPd". `[V]` glftpd.io. Practical reading: building a local image from the official download is clearly fine; publishing an image looks permitted if the LICENSE text ships inside it, but that is my reading of a short licence, not legal advice. `[?]`
- Source is not public. The bundled README says "the source code is not available to the general public yet". `[V]` `README` in tarball. A GitHub org repo `glftpd/glftpd` exists (pushed 2026-11-22, publishes `glftpd-2.18_dev-master-…` releases, no licence set, no README on `master`). `[V]` GitHub API. I did not check whether it contains source or only builds/issue tracking. `[?]`

### 1.2 How it is started (no standalone daemon)

- glftpd is **not a standalone daemon**: "A new instance of glftpd is started by inetd … each time a user connects." `[V]` `README` in tarball
- Supported launchers documented upstream: inetd, xinetd (`docs/README.xinetd`), systemd socket activation with `Accept=yes` (`docs/README.systemd`), rlinetd. `[V]` `glftpd.docs` section I step 9, both READMEs read
- Default port used by the docs/installer is 1337. `[V]` READMEs, `installgl.sh` changelog
- When started without tcpd, the first argument is a dummy ("with `glftpd` as bogus flag"): `server = /glftpd/bin/glftpd`, `server_args = glftpd -l -o -i`. `[V]` `docs/README.xinetd`
- Relevant command-line switches `[V]` `glftpd.docs` section I:
  - `-r<filepath>` path to glftpd.conf if not `/etc/glftpd.conf`
  - `-s<filepath>` path to `glstrings.bin`
  - `-I <#>` ident lookup timeout in seconds, **`0` disables ident lookups**
  - `-n <#>` number of DNS retries, `0` disables DNS resolving
  - `-Q <#>` seconds to wait for a data connection to be created (default 15), `-q <#>` seconds to wait for new data during a transfer (default 60 since 2.16)
  - `-l` / `-o` / `-i` logging, `-b` / `-B` bouncer modes
- Prerequisite from the docs: "System V ipc support in kernel (shared memory)". `[V]` `glftpd.docs`. Each container has its own IPC namespace by default, so two glftpd containers do not share the `ipc_key` segment. `[M]`

### 1.3 Is the install scriptable?

- `installgl.sh` (v2.0.12 in the 2.17 tarball) is **interactive**: it has about 25 `read` prompts (tcpd, jail, glroot, service name, port, inetd type, TLS name, …) and no flags for unattended use. `[V]` read `installgl.sh`, `grep -n 'read '`
- The manual steps in `glftpd.docs` are trivially scriptable and are what a Dockerfile should do instead: extract → copy to `/glftpd` → `mkdir dev site ftp-data/msgs` → `libcopy.sh` → create device nodes → config in `/etc/glftpd.conf` → inetd entry → certificate. `[V]` `glftpd.docs` section I steps 1-11
- `libcopy.sh /glftpd` is non-interactive when given the root path. `[V]` read `libcopy.sh`. It is only needed for scripts that run inside the chroot (zipscript etc.), not for glftpd itself. `[V]` `glftpd.docs` ("Steps 4-7 are only needed for scripts")
- `create_server_key.sh [rsa|ecdsa] <name>` is non-interactive (self-signed, 9000 days, ECDSA secp384r1 by default). `[V]` read script. For the lab, skip it and install a cert issued by the lab CA.

### 1.4 Existing community images and repos

| Item | Status | Tag |
|---|---|---|
| `ghcr.io/silv3rr/docker-glftpd:latest` | Exists, single-arch manifest. Repo `silv3rr/docker-glftpd` last pushed 2026-01-18, not archived, no licence file. | `[V]` `docker manifest inspect`, GitHub API |
| Same repo, `Dockerfile` | `debian:trixie-slim`, installs `xinetd`, downloads the tarball at build time with SHA512 check (`GLFTPD_URL`/`GLFTPD_SHA` build args, **pinned to 2.16**), runs `libcopy.sh` and `create_server_key.sh`, entrypoint ends in `xinetd -dontfork`. Healthcheck is `bash -c '>/dev/tcp/localhost/1337'`. A 2.15 tarball is also vendored in `src/`. | `[V]` Dockerfile, entrypoint.sh, tree read |
| Same repo, runtime knobs | `GLFTPD_PASSWD`, `GLFTPD_PORT`, `GLFTPD_PASV_PORTS`, `GLFTPD_PASV_ADDR` (append ` 1` for NAT), `GLFTPD_CONF`, `GLFTPD_PERM_UDB`, `GLFTPD_SITE`. These are applied by the host-side `docker-run.sh`/`customizer.sh`, not by the container entrypoint (the entrypoint only handles `GLFTPD_PASSWD` and adds private-range IP masks to the `glftpd` user). | `[V]` docs/Variables.md, customizer.sh grep, entrypoint.sh |
| `jonarin/glftpd` (Docker Hub) | Exists, amd64, last updated 2026-11-14, about 170k pulls. Contents and glftpd version not inspected. | `[V]` Docker Hub API / `[?]` contents |
| `wickedsun/glftpd` (Docker Hub) | Stale, last updated 2020-04-02. | `[V]` Docker Hub API |
| `teqnodude/glftpd-installer` | Maintained (pushed 2026-11-22, Unlicense). It is a host installer (`install.sh` + `packages/`), no Dockerfile in the tree. Not a container solution. | `[V]` GitHub API tree |
| `glftpd/pzs-ng` (zipscript) | Maintained, v1.2.2 released 2026-10-20, BSD-3-Clause. Optional for the lab; only needed if the client's tests cover zipscript race output/`calc_crc`. | `[V]` GitHub API |

**Verdict:** no image is current (the best one pins 2.16, and 2.17 changed FXP behaviour, see 1.6). Build locally from the official tarball with a ~20-line Dockerfile. The silv3rr Dockerfile is a good reference to copy from. A working Dockerfile + entrypoint built and exercised in this session is in section 1.8.

### 1.5 Configuration directives that matter (glftpd.conf)

All from `glftpd.docs` (2.17, https://glftpd.io/latest/docs/glftpd.docs) and the default `glftpd.conf` in the tarball unless noted. `[V]`

**TLS**

- `CERT_FILE <path>` — PEM with key + cert; since 2.13 the whole chain in the PEM is loaded. `KEY_FILE <path>` optional separate key. RSA or ECDSA; DSA support was removed in 2.10. Default config value: `CERT_FILE /glftpd/ftpd-ecdsa.pem` (a host path, read before the chroot).
- `TLS_MIN_PROTOCOL` / `TLS_MAX_PROTOCOL` — values `TLSv1`, `TLSv1.1`, `TLSv1.2`, `TLSv1.3`. Default min is TLSv1.2, no max. (`ALLOWED_PROTOCOLS` was removed in 2.10.)
- `CIPHERS_FOR_CTRL` / `CIPHERS_FOR_DIR` / `CIPHERS_FOR_DATA` (TLS ≤1.2, OpenSSL cipher strings) and `CIPHERS13_FOR_CTRL` / `_DIR` / `_DATA` (TLS 1.3 suites). Separate cipher lists for control, listings and file data.
- `CURVES_LIST` (renamed from `ECDHE_CURVES` in 2.16). Default config comment shows `X25519MLKEM768:X25519:secp521r1`.
- `DHPARAM_FILE` — still described in `glftpd.docs`, but the changelog says "removed support for DHPARAM_FILE option" in 2.12. Treat as gone. `[V]` both texts read; they contradict each other
- `TLS_FTPS 1` — **implicit FTPS**: TLS from the start of the connection. It is a whole-instance switch, so implicit needs a second inetd service with its own config file (`-r`). Default 0.
- `TLS_KTLS 0|1|2` — kernel TLS; `2` adds zero-copy sendfile.
- `SSL_CLEAN_SHUTDOWN 0|1` — bidirectional TLS shutdown on data connections. Default off. Relevant to TLS 1.3 FXP, see 1.7.
- `userrejectsecure`, `userrejectinsecure`, `denydiruncrypted`, `denydatauncrypted` — per-user TLS enforcement. **All four are `!*` in the default config, so plaintext logins and plaintext data are allowed out of the box** (useful: one instance can serve both plain and TLS tests). The installer comment says RC8+ "does no longer support non-tls", which does not match the 2.17 default config I read. `[V]` default glftpd.conf / `[?]` whether plaintext login really works — checked empirically in 1.8

**Passive/active addressing**

- `pasv_addr <IP|hostname> [1|2]` — no flag: bind to and report this address. `1`: only report it (NAT). `2` (new in 2.16): bind address, paired with a preceding `… 1` line. Multiple lines rotate round-robin.
- `pasv_ports <X[-Y]> …` and `active_ports <X[-Y]> …` — port ranges for passive listeners and for the source port of active connections.
- `ifip <IPmask> … / elseip / endifip` — conditional config by client IP, documented precisely for giving LAN and WAN clients different `pasv_addr`. Useful to return the container IP to in-network peers and `127.0.0.1` to a host-side client.
- `bouncer_ip <IP…>` plus the `IDNT` command for bouncer setups.

**FXP**

- `allow_fxp <yes|no> <yes|no> <yes|no> [perms]` — FXP download allowed, FXP upload allowed, log to transfer.log. **Default is `allow_fxp yes yes no *`**, so FXP is on unless disabled.
- `pre_fxp_check <script>` — script hook that can veto FXP.
- **New in 2.17 and critical for a Docker lab**: "Destination addresses to localhost/loopback (127.0.0.0/8, ::1), private subnets (RFC 1918, link-local, cloud metadata), and reserved ports (< 1024) are now blocked by default for active data transfers." `[V]` changelog 2.17. New options, with defaults:
  - `deny_fxp_loopback yes|no [perms]` (default yes)
  - `deny_fxp_private yes|no [perms]` (default yes)
  - `fxp_min_port <port> [perms]` (default 1024)
  
  A Compose network is RFC 1918 space, so **out of the box 2.17 will refuse the active (PORT) leg of FXP between containers**. The lab config must set `deny_fxp_private no *` (and `deny_fxp_loopback no *` if anything goes through 127.0.0.1), and every server's passive range must stay ≥ 1024 or `fxp_min_port` must be lowered. Empirical confirmation in 1.8.

**Users and IP masks**

- `secure_ip <fields> <cidr bits> <hostnames 0|1|2> <need ident 0|1> <perms>` — rules for which IP masks may be *added* via `SITE ADDIP`/`ADDUSER`. Default config: `secure_ip 1 8 0 1 *` (fourth field 1 = ident required in the mask).
- `secure_pass <mask> <perms>` — password complexity; commented out by default.
- Default account: `glftpd` / `glftpd`, flag `1` (siteop), masks `*@127.0.0.1` and `*@::1` only. `[V]` `ftp-data/users/glftpd`, docs step 12
- Interactive way to add users: `SITE ADDUSER <user> <pass> <ident@ip>`, `SITE CHANGE <user> flags +1`, `SITE ADDIP`. `[V]` docs
- Non-interactive way (what the lab should do): write the files directly.
  - `/glftpd/etc/passwd` line: `user:$<8 hex salt>$<40 hex>:uid:gid:date:homedir:shell`, e.g. the shipped `glftpd:$c8aa2099$89be5753…:0:0:0:/site:/bin/false`. `[V]` file in tarball
  - The hash is **PBKDF2-HMAC-SHA1, 4-byte salt, 100 iterations, 20-byte output, hex**. `[V]` reproduced: `hashlib.pbkdf2_hmac('sha1', b'glftpd', bytes.fromhex('c8aa2099'), 100, 20).hex()` gives exactly the shipped hash `89be575337e36892c6d7f4181cad175d685162ad`. (Algorithm taken from `hashgen.c` in silv3rr/docker-glftpd, which credits pzs-ng/glftpd.)
  - `/glftpd/ftp-data/users/<name>`: copy `default.user`, add `USER`, `FLAGS`, `GROUP`, and `IP <ident>@<mask>` lines. Writing the file bypasses `secure_ip`, which only gates the SITE commands. `[V]` format read from shipped userfiles / `[?]` that `IP *@*` is accepted — checked in 1.8

**Other**

- `show_extension_utf8 yes` — adds `UTF8` to FEAT (off by default; glftpd does not transcode). `add_feat_capability <feat…>` — append arbitrary strings to FEAT (2.15+), handy for testing a client's FEAT parser.
- `path-filter` — the default only allows `[-A-Za-z0-9_.() ]` in names and rejects leading `.` or `-`. **Non-ASCII/UTF-8 filename tests will be rejected until this is relaxed.** 2.17 additionally rejects control characters in names on MKD/STOR/RNTO.
- `xdupe <masks>` — which files are reported on X-DUPE lines.
- `calc_crc <masks>` — on-the-fly CRC32 for uploads, passed to the zipscript.
- ASCII uploads are refused by default since 2.11a (`allow_ascii_uploads`); REST/SIZE are disabled in ASCII mode.
- `hide_incomplete_file_size`, `dl_incomplete`, `ignore_recursive_dirlist`, `nonumdir` (disables the `CWD <number>` shortcut) are worth knowing when listings look odd.

### 1.6 Protocol features (from docs/changelog; live FEAT capture is in 1.8)

| Feature | glftpd 2.17 | Evidence |
|---|---|---|
| AUTH TLS / AUTH SSL, PBSZ, PROT | yes | `[V]` strings in binary; docs |
| Implicit FTPS | yes, `TLS_FTPS 1` | `[V]` docs |
| TLS 1.3 | yes since 2.10 (OpenSSL 1.1.1+), now OpenSSL 4.0.3 with post-quantum key exchange (`X25519MLKEM768`) | `[V]` changelog 2.10, 2.16, 2.17 |
| TLS 1.0 / 1.1 | selectable via `TLS_MIN_PROTOCOL TLSv1`; whether the bundled OpenSSL 4.0.3 still negotiates them at its default security level is unknown | `[V]` option documented / `[?]` actually works |
| SSCN | yes ("Added support for SSCN command as alternate way of doing SSL FXP") | `[V]` changelog, binary strings |
| CPSV | yes | `[V]` docs (listed in the `cscript` command list), binary strings |
| PRET | accepted? not mentioned anywhere in docs or changelog, no `PRET` string found in the binary | `[?]` checked in 1.8 |
| CCC | string `CCC` present in the binary | `[?]` checked in 1.8 |
| XDUPE | yes (`SITE XDUPE` levels; `docs/x-dupe-info.txt` shipped) | `[V]` docs |
| EPSV / EPRT | yes since 2.08, protocols 1 and 2, `EPSV ALL` | `[V]` changelog 2.08 |
| CEPR | glftpd-specific: `CEPR ON` makes EPSV replies carry protocol and address, needed when `pasv_addr` differs from the control IP | `[V]` changelog 2.08 |
| IPv6 | yes (`docs/README.IPv6`, `tcp6` in inetd) | `[V]` docs |
| STAT -l | yes (listing over the control channel) | `[V]` changelog 2.17 mentions `STAT -l` sanitising |
| MDTM (query), SIZE, REST STREAM | yes | `[V]` binary strings, changelog |
| MLSD / MLST / MFMT | no mention in docs or changelog, no such strings in the binary | `[?]` checked in 1.8; expect absent |
| XCRC / XMD5 / HASH | no mention; CRC only exists server-side via `calc_crc` → zipscript | `[?]` checked in 1.8; expect absent |
| MODE Z | no mention | `[?]` checked in 1.8; expect absent |
| IDNT (bouncer) | yes | `[V]` docs |
| SITE WHO, SWHO, NEW, DUPE, UNDUPE, CHMOD, NUKE, WIPE, REQUEST, ONEL, USER(S), ADDIP, CHANGE, GIVE/TAKE, … | yes, with per-command permission lines (`-who`, `-chmod`, …) in glftpd.conf | `[V]` docs section III, default conf |
| SITE INVITE | not a built-in: no `-invite` permission line in the default config and not in the docs' command list. It is provided by sitebot scripts (pzs-ng/Tur) as a `site_cmd INVITE EXEC …` custom command. | `[V]` absent from docs/default conf / `[M]` that it comes from sitebot packages |
| Ident | glftpd does an RFC 931 ident lookup on connect unless `-I 0`; users are matched as `ident@ip` masks, `*@…` matches any ident | `[V]` docs |

### 1.7 TLS session reuse and TLS 1.3 on data connections (glftpd's own statements)

All `[V]` from the changelog (2.11 BETA 3 and 2.17 entries) and the `SSL_CLEAN_SHUTDOWN` text in `glftpd.docs`:

- glftpd does **not require** the data connection to resume the control session. (No such option exists in the docs.)
- With TLS 1.3 the server sends session tickets after the handshake. If a client uploads and closes without reading, the server's ticket write fails (OpenSSL issue 7948). glftpd's workaround: **it does not send TLS 1.3 tickets on data connections that only receive (uploads)**, "this however means that TLS session reuse isnt possible for uploads".
- Advice to client authors from the same entry: to keep session reuse in FXP, either send **CPSV to the sending server** ("reverse" FXP, so the upload goes to the side doing `SSL_accept()`), or use **SSCN with normal PASV** so the source is TLS server and the target TLS client. Without a ticket the peer "will still connect just fine but it needs to do the whole SSL handshake".
- Bidirectional `SSL_shutdown()` is off by default since 2.11; peers lacking the same workaround can see "Connection reset by peer", fixable with `SSL_CLEAN_SHUTDOWN 1`.
- 2.17 "Added peer-based data-channel TLS session caching to support client session resumption."
- 2.16 added a workaround for an OpenSSL bug "that causes upload errors from drftpd 4" (openssl issue 25254), so glftpd ↔ DrFTPD 4 TLS FXP is a known sore spot worth a matrix cell.
- 2.13 changed default ciphers "to allow glftpd to fxp with servers that have DSA certificate still".

### 1.8 Hands-on results: glftpd 2.17 built and run in Docker this session

Everything in this subsection is `[V]` by commands run on this machine against a locally built image (`lfxplab-glftpd:2.17`, `debian:13-slim` base, xinetd, official 2.17 tarball). The build files are in the lab directory described in section 8.

**Build and start**

- Non-interactive build works: verify SHA512, `tar --strip-components=1 -C /glftpd`, `mkdir dev site ftp-data/msgs`, `./libcopy.sh /glftpd`, then at container start `mknod` the four device nodes and `exec xinetd -dontfork`. No extra capabilities or `privileged` needed with Docker's default capability set (it includes `SYS_CHROOT`, `MKNOD`, `SETUID`, `SETGID`, `NET_BIND_SERVICE`).
- Banner observed: `220 MY SITE NAME (glFTPd 2.17 [2.17] (39d7523) (Oct 20 2026) 64BiT Linux +TLS(OpenSSL 4.0.3 29 Sep 2026) +SSP +zlib-ng(2.3.3)) ready.`
- **Login delay gotcha, measured.** Time from TCP connect to the 220 banner, client on the Docker host:
  - default arguments (`-l -o -i`): **19.0 s**
  - `-n 0` (DNS off), ident still on: **5.0 s**
  - `-I 0 -n 0` (ident off, DNS off): **0.02 s**
  
  So in a container always pass `-I 0 -n 0`. The 5 s is the ident lookup to the client's port 113 timing out, the rest is reverse DNS through Docker's embedded resolver.
- Plaintext login and plaintext data work with the default config (the `userreject*`/`deny*uncrypted` lines are `!*`), and AUTH TLS works on the same port. One instance serves both.
- Control connection negotiated `TLSv1.3` / `TLS_AES_256_GCM_SHA384` with a Python/OpenSSL client using the lab CA cert chain in `CERT_FILE` (key + cert + CA in one PEM).
- User created without any SITE command: a `passwd` line with a PBKDF2-SHA1 hash computed offline plus a userfile derived from `default.user` with `IP *@*`. Login as that user worked from a non-loopback address, so `IP *@*` is accepted when written directly.
- `pasv_ports 50100-50149` honoured: PASV/EPSV/CPSV replies were all inside the range. With no `pasv_addr`, PASV reports the container's own address (`227 Entering Passive Mode (10,213,77,11,195,197)`).

**FEAT, verbatim (identical before and after AUTH TLS)**

```
211- Extensions supported:
 AUTH TLS
 AUTH SSL
 PBSZ
 PROT
 CPSV
 SSCN
 MDTM
 SIZE
 REST STREAM
 SYST
 EPRT
 EPSV
 CEPR
211 End
```

**Command-by-command observations**

| Command | Reply observed | Meaning for the client |
|---|---|---|
| `PRET LIST`, `PRET RETR f` | `500 'PRET …': Command not understood.` | glftpd has **no PRET**. Do not send it unless FEAT lists it. |
| `SSCN`, `SSCN ON`, `SSCN OFF` | `200 SSCN:CLIENT METHOD` for all three, in any order, with and without TLS | The reply text does **not** reflect the argument on 2.17. Do not parse it to learn the state; track the state client-side. Whether `SSCN OFF` really switches back is tested in section 3. |
| `CPSV` | `227 Entering Passive Mode (10,213,77,11,195,200)` | Same reply format as PASV. |
| `PROT P` / `PROT C` | `200 Protection set to Private` / `200 Protection set to Clear`; `PROT S`, `PROT E` → `504` | |
| `SITE XDUPE 3` | `200 Activated extended dupe mode 3.` | XDUPE is a SITE command; bare `XDUPE` → 500. |
| `STAT -l` | `213- status of -l:` + `total N` + unix `ls -l` lines + `213 End of Status` | Works plain and under TLS. |
| `LIST`, `LIST -al`, `NLST` | OK, unix long format, first line `total N` | |
| `MLSD`, `MLST`, `OPTS MLST` | 500 | No RFC 3659 machine listings. |
| `MDTM f` | `213 20261129182824` | Query only. `MDTM <time> f` is treated as a filename (550). |
| `MFMT`, `SITE UTIME` | 500 | No way to set mtime. |
| `SIZE f` | `213 4096` | |
| `XCRC`, `XMD5`, `XSHA1`, `HASH` | 500 | No checksum commands. |
| `MODE Z` | 500 (`MODE S` → 200) | No compression. |
| `EPSV` | `229 Entering Extended Passive Mode (|||50135|)` | |
| `CEPR ON` | `200 Custom Extended Passive Reply enabled` | |
| `CCC` | 500 | No CCC. |
| `CLNT`, `OPTS UTF8 ON`, `LANG`, `HOST` | 500 | `OPTS UTF8 ON` fails with the default config (no `show_extension_utf8`). |
| `REST 100` | `350 Restarting at 100. Send STORE or RETRIEVE to initiate transfer.` | |
| `ALLO 100` | `202 ALLO command ignored.` | |
| `ABOR` (idle, after PASV) | `225 ABOR command successful.` | |
| `SITE HELP`, `SITE WHO`, `SITE NEW`, `SITE DUPE x`, `SITE CHMOD 644 f`, `SITE IDLE 100`, `SITE STAT` | all 200 (multi-line `200-` blocks; `SITE STAT` answers `226-`/`226`) | Note `SITE STAT` uses reply code **226**, which a naive client could mistake for a transfer completion. |
| `SITE INVITE nick` | `500 'SITE INVITE nick': Command not understood.` | Confirms INVITE is not built in. |

`SYST` → `215 UNIX Type: L8`.

**FXP in a private Docker network: the 2.17 anti-bounce default, observed**

With the shipped defaults (no `deny_fxp_private` line), two glftpd 2.17 containers on a `10.213.77.0/24` bridge refuse to FXP with each other, in both roles:

```
gl1 > PORT 10,213,77,12,196,18
gl1 < 500 Illegal PORT command: private network address disallowed.
```
```
gl1 > RETR x2116508.bin            (gl1 was the passive side, gl2 connected in)
gl1 < 425 Transfers to private network addresses are disallowed.
```
`error.log`: `SECURITY : User 'tester' attempted PORT to private network address 10.213.77.12:50194 (disallowed)`.

After adding `deny_fxp_private no *` and `deny_fxp_loopback no *` to glftpd.conf, every case below passes. **These two lines are mandatory in the lab config.** A client should recognise these two replies and surface them as "site forbids FXP to private addresses", not as a generic failure.

---

## 2. glftpd ↔ glftpd FXP, observed sequences

All `[V]`: run this session with `tools/fxp.py` (raw sockets, transcript printed) from a client container on the lab network. Transcripts are saved in `reference/transcript-gl1-gl2-*.txt`, the full matrix in `reference/matrix-gl.txt`. Both servers negotiated TLS 1.3 on the control channel.

### 2.1 Result matrix (gl1 → gl2 and gl2 → gl1 gave identical results)

| Mode | Passive side = destination | Passive side = source |
|---|---|---|
| Plain (no TLS) | OK | OK |
| TLS control, `PROT C` data | OK | OK |
| `PROT P`, neither SSCN nor CPSV | **FAIL** 435 | **FAIL** 435 |
| `PROT P` + `SSCN ON` on the active (PORT) side | OK | OK |
| `PROT P` + `SSCN ON` on the passive (PASV) side | OK | OK |
| `PROT P` + `CPSV` instead of `PASV` | OK | OK |

So against glftpd any of the three secure-FXP methods works in either direction, and `SSCN ON` may be sent to either end. The rule is simply that **exactly one** end must be switched to TLS-client role.

### 2.2 Plain FXP, exact sequence that worked

```
gl1 > TYPE I                      gl1 < 200 Type set to I.
gl2 > TYPE I                      gl2 < 200 Type set to I.
gl2 > PASV                        gl2 < 227 Entering Passive Mode (10,213,77,12,195,244)
gl1 > PORT 10,213,77,12,195,244   gl1 < 200 PORT command successful.
gl2 > STOR x9789875.bin
gl1 > RETR x9789875.bin
gl1 < 150 Opening BINARY mode data connection for x9789875.bin (300000 bytes).
gl2 < 150 Opening BINARY mode data connection for x9789875.bin.
gl1 < 226- [Ul: 0.3MiB] [Dl: 0.3MiB] [Speed: 547398.00KiB/s] [Free: 128463MB]
gl1 < 226  [Section: DEFAULT] [Credits: 14.6MiB] [Ratio: UL&DL: Unlimited]
gl2 < 226- [Ul: 0.3MiB] [Dl: 0.0MiB] [Speed: 215730.00KiB/s] [Free: 128463MB]
gl2 < 226  [Section: DEFAULT] [Credits: 14.6MiB] [Ratio: UL&DL: Unlimited]
gl2 > SIZE x9789875.bin           gl2 < 213 300000
```

Parsing notes: the completion reply is a **two-line `226-` / `226 ` block** carrying stats, and its last line starts with `226 ` followed by a second space. The STOR/RETR are sent to the passive side first, then the active side.

### 2.3 TLS FXP with SSCN, exact sequence that worked

```
gl1 > AUTH TLS      gl1 < 234 AUTH TLS successful        (TLSv1.3 TLS_AES_256_GCM_SHA384)
gl2 > AUTH TLS      gl2 < 234 AUTH TLS successful
(USER/PASS on both)
gl1 > TYPE I        gl1 < 200 Type set to I.
gl1 > PBSZ 0        gl1 < 200 PBSZ 0 successful
gl1 > PROT P        gl1 < 200 Protection set to Private
gl2 > TYPE I / PBSZ 0 / PROT P    (same replies)
gl1 > SSCN ON                     gl1 < 200 SSCN:CLIENT METHOD
gl2 > PASV                        gl2 < 227 Entering Passive Mode (10,213,77,12,196,14)
gl1 > PORT 10,213,77,12,196,14    gl1 < 200 PORT command successful.
gl2 > STOR x6552475.bin
gl1 > RETR x6552475.bin
gl1 < 150 Opening BINARY mode data connection for x6552475.bin (300000 bytes) using SSL/TLS.
gl2 < 150 Opening BINARY mode data connection for x6552475.bin using SSL/TLS.
gl1 < 226- … / 226 …
gl2 < 226- … / 226 …
gl2 > SIZE x6552475.bin           gl2 < 213 300000
```

### 2.4 TLS FXP with CPSV, exact sequence that worked

Identical to 2.3 except no `SSCN` and the passive side gets `CPSV`:

```
gl2 > CPSV                        gl2 < 227 Entering Passive Mode (10,213,77,12,195,255)
gl1 > PORT 10,213,77,12,195,255   gl1 < 200 PORT command successful.
gl2 > STOR x1027841.bin
gl1 > RETR x1027841.bin
gl1 < 150 … using SSL/TLS.        gl2 < 150 … using SSL/TLS.
gl1 < 226 …                       gl2 < 226 …
```

### 2.5 What failure looks like when neither SSCN nor CPSV is used

Both sides answer 150, then both report 435 about 15 seconds later (the `-Q` data-connection timeout):

```
gl1 < 150 Opening BINARY mode data connection for x6939180.bin (300000 bytes) using SSL/TLS.
gl2 < 150 Opening BINARY mode data connection for x6939180.bin using SSL/TLS.
gl1 < 435 Failed TLS negotiation on data channel (SSL_accept(data): (SSL_ERROR_SSL) error:0A000126:SSL routines::unexpected eof while reading), disconnected
gl2 < 435 Failed TLS negotiation on data channel (timeout), disconnected
```

The control connections stay usable afterwards (SIZE/DELE answered). Client implication: the read timeout for the final reply must exceed the server's data-connection timeout, and 435 is the reply code to match.

### 2.6 Other behaviour seen while driving glftpd

- Default userfile has `LOGINS 2 0 -1 -1` (2 simultaneous logins per account). Closing sockets without `QUIT` and reconnecting quickly produced `530 Sorry, your account is restricted to 2 simultaneous logins.` The lab's user template sets `LOGINS 50 0 -1 -1`; the client's tests for the 530 case can use the stock `glftpd` account.
- FXP of a file onto the same server under the same name while it is open: `553 File is being uploaded by tester`.
- `SIZE` on a missing file: `550 x: No such file or directory.`

---

## 3. ProFTPD, Pure-FTPd, vsftpd: what was built and verified hands-on

All three were built from Debian 13 (trixie) packages on `debian:13-slim` rather than taken from community images, because the lab needs full control of the config and the distro packages are security-maintained. Versions installed this session `[V]` (`dpkg -l` / banners): **ProFTPD 1.3.8c** (`proftpd-core` + `proftpd-mod-crypto` 1.3.8.c+dfsg-4+deb13u5), **Pure-FTPd 1.0.50** (`pure-ftpd` 1.0.50-2.2+b2), **vsftpd 3.0.5** (3.0.5-0.2), all linked against **OpenSSL 3.5.9**. Upstream is newer for two of them: ProFTPD 1.3.9f / 1.3.10rc6 (2026-11-19) and Pure-FTPd 1.0.54 (2026-04-28) `[V]` GitHub releases API.

Maintained community images, if preferred `[V]` Docker Hub API (last-updated dates, architectures):

| Image | Last updated | Arch | Note |
|---|---|---|---|
| `instantlinux/proftpd` | 2026-11-14, tag `1.3.9e-r1` | amd64, arm/v6, arm/v7, arm64 | Alpine. Config layout not inspected `[?]` |
| `kibatic/proftpd` | 2025-03-14 | amd64 | stale-ish |
| `stilliard/pure-ftpd` | 2026-11-15, tags `trixie-1.0.50`, `bookworm-1.0.50`, `latest` | amd64 | most used (40M pulls) |
| `crazymax/pure-ftpd` | 2026-11-12, tag `1.0.54` | amd64, arm/v6, arm/v7, arm64, ppc64le | Alpine, current upstream version |
| `delfer/alpine-ftp-server` (vsftpd) | 2026-11-14 | amd64, arm/v6, arm/v7, arm64 | |
| `garethflowers/ftp-server` (vsftpd) | `latest` 2025-01-09, `edge` 2026-03-27 | many | |
| `fauria/vsftpd` | 2023-01-27 | amd64 | CentOS 7 based, stale: avoid |
| `panubo/vsftpd`, `bogem/ftp`, `markhobson/vsftpd`, `lhauspie/vsftpd-alpine` | 2017-2022 | amd64 | stale: avoid |

### 3.1 ProFTPD 1.3.8c — config that works (`conf/proftpd.conf`) `[V]`

- Debian builds almost everything as DSO. A hand-written config must `ModulePath /usr/lib/proftpd` and `LoadModule` what it uses, otherwise even core-looking directives fail: observed `fatal: unknown configuration directive 'AllowOverwrite'` until `LoadModule mod_xfer.c` was added, and `unknown configuration directive 'IdentLookups'` (that directive lives in `mod_ident`, not loaded; with the module absent ProFTPD does no ident lookups at all).
- Modules loaded in the lab: `mod_ls`, `mod_xfer`, `mod_site_misc` (SITE UTIME/SYMLINK/MKDIR/RMDIR), `mod_copy` (SITE CPFR/CPTO), `mod_deflate` (MODE Z, needs `DeflateEngine on`), `mod_digest` (XCRC/XMD5/XSHA*/HASH), `mod_delay`, `mod_tls`.
- **FXP**: `AllowForeignAddress on`. Default is off. `[V]` proftpd.org FXP howto + observed
- **Passive range**: `PassivePorts 50300 50349`. Advertised address when NATed: `MasqueradeAddress <ip|name>` `[V]` FXP howto mentions both; `MasqueradeAddress` not exercised here.
- **TLS (explicit)**: `TLSEngine on`, `TLSProtocol TLSv1.2 TLSv1.3`, `TLSRSACertificateFile`, `TLSRSACertificateKeyFile`, `TLSRequired off`, `TLSOptions NoSessionReuseRequired`. Negotiated TLSv1.3 / TLS_AES_256_GCM_SHA384.
- **TLS (implicit)**: a second `<VirtualHost 0.0.0.0>` with `Port 990` and `TLSOptions UseImplicitSSL`, as recommended in the mod_tls docs. `[V]` docs; implicit login is exercised in section 5.
- **Session reuse**: by default (since 1.3.3rc1) mod_tls rejects data connections that do not resume the control session; `TLSOptions NoSessionReuseRequired` relaxes it. `[V]` mod_tls docs and source (`"client did not reuse TLS session, rejecting data connection"`). The source comment says session tickets are handled for TLS 1.3. The check is skipped after `CCC`. **For FXP the option is required**: the peer server can never resume the client's session.
- **Users**: `AuthOrder mod_auth_file.c` + `AuthUserFile`, created with `printf 'tester\n' | ftpasswd --passwd --file=… --name=tester --uid=1000 --gid=1000 --home=/srv/ftp --shell=/bin/false --stdin`, file mode 600, plus `RequireValidShell off` and `DefaultRoot ~`.
- `UseReverseDNS off` to avoid lookup delays. Login took 0.4 s (mod_delay disabled with `DelayEngine off`).
- Started in the foreground with `proftpd -n -c <conf>`. No extra capabilities needed.

### 3.2 Pure-FTPd 1.0.50 — command line that works (`conf/pureftpd-start.sh`) `[V]`

- **Capabilities gotcha**: the Debian binary exits immediately with status 252 and no output under Docker's default capability set. Bisected: it starts only with **both `SYS_NICE` and `DAC_READ_SEARCH` added** (`cap_add: [SYS_NICE, DAC_READ_SEARCH]`). Neither alone is enough; `NET_ADMIN` is not needed. Community images may be built differently; not checked `[?]`.
- Started as `pure-ftpd -l puredb:/etc/pure-ftpd/pureftpd.pdb -E -H -j -w -Y 1 -p 50400:50449 -S 21` (foreground by default).
  - `-w` allow FXP for authenticated users (`-W` would also allow it for anonymous) `[M]` flag meaning; `[V]` that FXP works with it, see matrix
  - `-Y 1` accept both plaintext and TLS (`2` = TLS required for login, `3` = also for data) `[M]` meaning of 2/3
  - `-p 50400:50449` passive range; `-P <ip>` forces the advertised PASV address `[M]`
  - `-E` no anonymous, `-H` no DNS lookups, `-j` create home directories
- Certificate: key + cert (+ chain) concatenated in `/etc/ssl/private/pure-ftpd.pem`, mode 600. Negotiated TLSv1.3.
- **Users**: `printf 'tester\ntester\n' | pure-pw useradd tester -u ftpuser -d /srv/ftp -f <passwd file> -m -F <pdb file>` (needs a system user to map to).
- Login took about 2.2 s per session in every run, against 0.1-0.4 s for the other servers. Probably the deliberately slow password hash chosen by `pure-pw` `[?]`. It matters for test-suite duration.
- Implicit FTPS: not available in the Debian build; upstream has a compile-time `--with-implicittls` `[M]`. Not needed since glftpd, ProFTPD and vsftpd cover implicit.

### 3.3 vsftpd 3.0.5 — config that works (`conf/vsftpd.conf`) `[V]`

- **Config ownership gotcha**: vsftpd exits with status 2 and prints nothing when the config file is not owned by root. A bind-mounted file owned by the host user triggers this. The start script copies it to a root-owned path first.
- **PID 1 gotcha**: with vsftpd as PID 1 the container ran fine for plaintext sessions and then died with **exit code 139 on the first AUTH TLS session**. The same config and client worked when vsftpd was not PID 1, and `init: true` in Compose fixed it (two attempts needed, root cause not investigated further).
- **FXP**: `pasv_promiscuous=YES` and `port_promiscuous=YES`.
- **Passive range**: `pasv_min_port=50500`, `pasv_max_port=50549`; `pasv_address=` for a NATed advertised address (not exercised).
- **TLS**: `ssl_enable=YES`, `rsa_cert_file`, `rsa_private_key_file`, `force_local_logins_ssl=NO`, `force_local_data_ssl=NO`, **`require_ssl_reuse=NO`** (default YES; must be NO for FXP and for clients that do not resume), `ssl_ciphers=HIGH` (the built-in default is a legacy `DES-CBC3-SHA`-style string `[M]`). Negotiated TLSv1.3.
- Container specifics: `seccomp_sandbox=NO`, `allow_writeable_chroot=YES`, `background=NO`, `listen=YES`.
- **Users**: system users (`useradd` + `chpasswd`) through the packaged PAM service.
- **FEAT does not advertise `AUTH TLS`** even with `ssl_enable=YES` (verbatim FEAT in section 5), yet `AUTH TLS` is accepted. A client that only offers TLS when FEAT lists it will silently stay in plaintext against this server.

---

## 4. Secure FXP: who implements what, and the observed matrix

### 4.1 Which server can switch to TLS-client role on the data channel

In an FXP with `PROT P` on both ends, both servers would act as TLS servers on the data connection and the handshake dies (observed: glftpd `435 Failed TLS negotiation on data channel`, ProFTPD `425 Unable to build data connection: Operation not permitted`). One end has to be told to act as TLS client: `SSCN ON` (either end) or `CPSV` (the passive end).

| Server | SSCN | CPSV | PRET | Evidence |
|---|---|---|---|---|
| glftpd 2.17 | yes | yes | no (500) | `[V]` FEAT + live FXP |
| ProFTPD 1.3.8c mod_tls | yes (`SSCN` query → `200 SSCN:SERVER METHOD`, `SSCN ON` → `200 SSCN:CLIENT METHOD`, `SSCN OFF` → `200 SSCN:SERVER METHOD`) | no (`500 CPSV not understood`) | no (`500 PRET not understood`) | `[V]` live + mod_tls.c source (`tls_sscn`, `pr_feat_add("SSCN")`). The mod_tls HTML docs do not mention SSCN at all. Source also shows directory listings always use server mode regardless of SSCN. |
| Pure-FTPd 1.0.50 | no (500) | no (500) | accepted as a no-op (`200 Ready to proceed`, listed in FEAT) | `[V]` live |
| vsftpd 3.0.5 | no (500) | no (500) | no (500) | `[V]` live |
| DrFTPD 4 | see section 6 | see section 6 | required | section 6 |

Consequence: a TLS-protected FXP is possible only if **at least one** of the two servers is glftpd, ProFTPD (or DrFTPD). Pure-FTPd ↔ vsftpd, Pure-FTPd ↔ Pure-FTPd and vsftpd ↔ vsftpd can only do plaintext-data FXP.

### 4.2 Interop bug found: glftpd as TLS client sending to ProFTPD truncates the file

Observed `[V]` with stock glftpd 2.17 config (`SSL_CLEAN_SHUTDOWN` unset) → ProFTPD 1.3.8c, TLS 1.3, 300000-byte file, in all three ways of making glftpd the TLS client (SSCN ON on glftpd as active side, SSCN ON on glftpd as passive side, CPSV on glftpd):

```
gl1 < 150 Opening BINARY mode data connection for x1397814.bin (300000 bytes) using SSL/TLS.
proftpd < 150 Opening BINARY mode data connection for x1397814.bin
gl1 < 226- [Ul: 0.9MiB] [Dl: 1.4MiB] …            <- glftpd reports success
proftpd < 426 Transfer aborted. Data connection closed
proftpd > SIZE x1397814.bin
proftpd < 213 294912                               <- 5088 bytes missing
```

- The sender says 226, the receiver says 426, and the destination file is short. **A client must check both final replies and compare SIZE after every FXP**, and must not treat the source's 226 as success.
- The same transfer works when ProFTPD is the TLS client instead (`SSCN ON` sent to ProFTPD), and ProFTPD → glftpd works in every mode.
- Setting **`SSL_CLEAN_SHUTDOWN 1`** in glftpd.conf fixes it: all three failing variants then deliver 300000 bytes and both sides answer 226. This matches the glftpd changelog warning that disabling bidirectional shutdown "will cause issues with clients or fxp sources that dont have the previous workaround". `[V]` retested
- Lab design consequence: keep **gl1 stock** and give **gl2 `SSL_CLEAN_SHUTDOWN 1`**, so both behaviours stay under test. Client design consequence: when one end is glftpd and the other is not, prefer sending `SSCN ON` to the non-glftpd end if it supports SSCN; otherwise expect possible tail truncation on glftpd → other uploads.

### 4.3 Observed matrix

Cell legend: OK = both servers replied 226 and `SIZE` on the destination matched. "P=dst" means the destination got PASV/CPSV and the source got PORT; "P=src" the reverse. All runs TLS 1.3 unless stated. Raw output: `reference/matrix-*.txt`.

(The complete table for all five servers is in 4.4 once the full run finishes; partial results that are already final:)

| Pair | Plain | PROT P, no SSCN/CPSV | SSCN ON → glftpd | SSCN ON → other | CPSV → glftpd | CPSV → other |
|---|---|---|---|---|---|---|
| glftpd ↔ glftpd | OK | FAIL 435 | OK | OK | OK | OK |
| glftpd(stock) → ProFTPD | OK | FAIL 435/425 | **FAIL 426, truncated** | OK | **FAIL 426, truncated** | refused (500) |
| glftpd(`SSL_CLEAN_SHUTDOWN 1`) → ProFTPD | OK | FAIL | OK | OK | OK | refused (500) |
| ProFTPD → glftpd | OK | FAIL 425/435 | OK | OK | OK | refused (500) |
| glftpd → Pure-FTPd | OK | FAIL | OK | refused (500) | OK | refused (500) |
| Pure-FTPd → glftpd | OK | FAIL | OK | refused (500) | OK | refused (500) |
| ProFTPD ↔ Pure-FTPd | OK | FAIL | n/a | see 4.4 | n/a | refused |


---

## 6. Legacy FTPS server, SFTP server, DrFTPD

### 6.1 Deliberately legacy FTPS server (for the client's OpenSSL "legacy site" path)

**Build: ProFTPD 1.3.8c from Debian 13 with OpenSSL 3.5.9, legacy forced purely by configuration.** No old distro image or old OpenSSL build is needed: Debian's OpenSSL 3.5 still negotiates TLS 1.0/1.1 when the cipher string carries `@SECLEVEL=0`. `[V]` built and tested this session (`conf/proftpd-legacy.conf`, service `legacy`, same image as the `proftpd` service).

The two directives that do the work, inside `<IfModule mod_tls.c>`:

```
TLSProtocol    TLSv1 TLSv1.1
TLSCipherSuite ECDHE-RSA-AES256-SHA:ECDHE-RSA-AES128-SHA:AES256-SHA:AES128-SHA:DES-CBC3-SHA:@SECLEVEL=0
```

Three listeners on one container, each a different legacy flavour, observed with `openssl s_client` `[V]`:

| Port | Config | TLS 1.0 client | TLS 1.1 client | TLS 1.2 client | TLS 1.3 / default modern client |
|---|---|---|---|---|---|
| 21 explicit | `TLSProtocol TLSv1 TLSv1.1`, CBC-SHA1 + 3DES suites, `@SECLEVEL=0`, **FEAT denied** via `<Limit FEAT> DenyAll` | OK, `ECDHE-RSA-AES256-SHA` | OK | fails: `unsupported protocol` | fails: `tlsv1 alert protocol version` (alert 70) |
| 990 implicit | `TLSProtocol TLSv1`, RSA key exchange only (`AES256-SHA:AES128-SHA:DES-CBC3-SHA`), `TLSOptions UseImplicitSSL` | OK, `AES256-SHA` | not tested | fails: `unsupported protocol` | fails |
| 2121 explicit | `TLSProtocol TLSv1.2` but **RSA key exchange + CBC only** (`AES256-SHA256:AES128-SHA256:AES256-SHA:AES128-SHA`) | fails (alert 70) | not tested | OK with a permissive client (`AES256-SHA256`); **fails with an ECDHE+AEAD-only offer** (`alert handshake failure` 40, server log `no shared cipher`) | fails |

- Port 2121 is the interesting one for rustls: the protocol version is acceptable but rustls implements only ECDHE AEAD suites for TLS 1.2 `[M]`, so the handshake must fail with alert 40 and the client has to fall back to the OpenSSL backend. The "ECDHE+AEAD-only offer" row above imitates that with `openssl s_client -tls1_2 -cipher ECDHE+AESGCM:ECDHE+CHACHA20` `[V]`; the real rustls behaviour is not tested here `[?]`.
- The lab cert for this server is **signed with SHA-1** (`openssl x509 -req -sha1 …`, verified `sha1WithRSAEncryption`), so a client using OpenSSL 3 defaults also has to lower its own security level to verify it. That is realistic for old sites.
- A client-side OpenSSL 3.x backend needs both `MinProtocol`/`set_min_proto_version(TLS1_VERSION)` and cipher string `…:@SECLEVEL=0`; setting only the minimum version is not enough. `[V]` the test client connected only with `ALL:@SECLEVEL=0`
- This server keeps ProFTPD's default `AllowForeignAddress off`, so it also serves as the **"rejects FXP" fixture**.
- Not covered: SSLv3 and RC4. Debian's OpenSSL has them compiled out `[M]`. If a test for those is ever wanted it needs a custom OpenSSL 1.0.2 build; I would not bother.
- vsftpd alternative: `ssl_tlsv1=YES` + `ssl_ciphers=…:@SECLEVEL=0` should give the same effect `[?]`, but the Debian vsftpd 3.0.5 build rejected a config containing `ssl_tlsv1_1`/`ssl_tlsv1_2` lines in my test (exit 2, cause not isolated), so ProFTPD is the safer base.

### 6.2 SFTP: one OpenSSH server

Built from Debian 13 `openssh-server` (`conf/sshd_config`, `conf/sftp-start.sh`, service `sftp`) `[V]` starts and listens; login test in section 8.

- `Subsystem sftp internal-sftp`, `ChrootDirectory /srv/sftp`, `ForceCommand internal-sftp`, `UsePAM no`, `UseDNS no`, password **and** public-key auth enabled.
- User `tester` / `tester`; client key `certs/ssh/client_ed25519`; host keys are **pre-generated and committed with the lab** (`ssh_host_ed25519_key`, `ssh_host_rsa_key`) so host-key fingerprints are stable across rebuilds and known-hosts handling can be tested.
- Chroot gotcha: the chroot directory must be owned by root and not writable by the user; the writable area is `/upload` inside it. `[M]` standard sshd rule, applied in the start script
- Ready-made images, if preferred `[V]` Docker Hub API: `linuxserver/openssh-server` (updated 2026-11-22, OpenSSH 10.3_p1, amd64 + arm64) and `atmoz/sftp` (tags `alpine` 2026-11-06 and `debian` 2026-11-04, amd64 only; **its `latest` tag dates from 2024-07-14**, so pin `alpine` or `debian`). `emberstack/sftp` is stale (2024-07).

### 6.3 Results after the first write-up of 6.1/6.2 (legacy, SFTP)

All `[V]` from `tools/smoke.py` and an `sftp` batch session run from the client container; raw output in `reference/smoke.txt`.

- **legacy**: explicit TLS 1.0 → login, upload, download, LIST all OK (`TLSv1 ECDHE-RSA-AES256-SHA`, data session resumed). Explicit TLS 1.1 → OK. Client restricted to TLS ≥ 1.2 → fails as intended with `tlsv1 alert protocol version`. Implicit TLS 1.0 on 990 → OK.
- **sftp**: OpenSSH_10.0p2 (Debian 13). Public-key login with `certs/ssh/client_ed25519` and strict host-key checking against the pre-generated host key worked; put/get/ls/rm verified with a byte-compare. The session starts in `/upload` (the user's home inside the chroot). A shell request is answered with `This service allows sftp connections only.` Password login is enabled in the config but was **not** exercised `[?]`.
- **vsftpd implicit FTPS**: the first smoke run reported `Connection refused` on 990 because only the explicit listener existed. `conf/vsftpd-start.sh` was then extended to start a second vsftpd process with `implicit_ssl=YES` / `listen_port=990`. Re-tested in the final bring-up: implicit login, upload, download and LIST on 990 all OK (section 10). `[V]`

### 6.4 DrFTPD (master + slave)

**Image availability**

- Upstream README advertises `ghcr.io/drftpd-ng/drftpd:master-latest` and `:slave-latest`. `[V]` README. **Both are not anonymously pullable**: `docker pull` and `docker manifest inspect` return `unauthorized` (the silv3rr glftpd image on the same registry pulls fine, so it is the package's visibility, not my setup). `[V]`
- Releases: last stable tag **4.0.11 (2023-03-02)**; **4.0.12-beta1/beta2 published 2026-11-22**; repo pushed 2026-11-29. No release assets (no prebuilt tarballs). GPL-2.0. Needs Java 17. `[V]` GitHub API, README
- So: **build from source**. `drftpd/Dockerfile` is upstream's Dockerfile with a `git clone --depth 1 --branch ${DRFTPD_REF}` step (default `4.0.12-beta2`), `amazoncorretto:17-alpine3.19` base, Maven build inside the image, two targets `drftpd-master` and `drftpd-slave`. Both targets **built successfully** this session (about 500 MB each; the Maven stage takes several minutes and downloads its dependencies from Maven Central). `[V]` Version string at runtime: `DrFTPD 4.0.12-git`, commit `87d6ba0`, OpenJDK 17.0.17.

**Configuration that works** `[V]` (`conf/drftpd-master-start.sh`, `conf/drftpd-slave-start.sh`)

- Only `*.conf.dist` files ship; a `.conf` is needed only for files you change. Master: `config/master.conf` (`master.port=2121` FTP, `master.bindport=1099` slave link, `ident.lookup.timeout`), `config/perms.conf`.
- `perms.conf` uses **glftpd-style directives**: `pasv_ports 50600-50624`, `pasv_addr`, `bouncer_ips`, `userrejectsecure`, `userrejectinsecure`, `denydiruncrypted`, `denydatauncrypted`, `deny_upfxp`, `deny_dnfxp`. `[V]` perms.conf.dist read
- **Default is TLS-only**: `userrejectinsecure *`, `denydiruncrypted *`, `denydatauncrypted *`. A plaintext login gets `530 USE SECURE CONNECTION` then `421 Closing Connection`. `[V]` The lab flips the three to `!*` so both plaintext and TLS can be tested.
- TLS: a PKCS12 keystore `config/drftpd.key`, alias `drftpd`, password `drftpd` (upstream `genkey.sh` makes a self-signed EC one with `keytool`). The lab builds it from the lab CA cert: `openssl pkcs12 -export -name drftpd -inkey … -in … -certfile ca.crt -passout pass:drftpd -out config/drftpd.key`. Protocols default to `protocol.1=TLSv1.2`, `protocol.2=TLSv1.3`; ciphers to AEAD only (`cipher.whitelist.1=.*_(POLY1305_SHA256|GCM_SHA384|GCM_SHA256).*`). The slave needs the same keystore.
- Slave: `slave.name`, `master.host`, `master.bindport`, `slave.portfrom`/`slave.portto` (lab: 50650-50699), `slave.masterSSL=true`.
- Default account `drftpd` / `drftpd`, usable from 127.0.0.1 only. Bootstrap done by the master start script over the control port from localhost with busybox `nc`: `SITE ADDSLAVE slave1`, `SITE SLAVE slave1 ADDMASK *@10.213.77.*`, `SITE ADDIP drftpd *@10.213.77.*`. All three returned 200 and `SITE SLAVES` then showed `slave1: ONLINE`. `[V]`
- The slave process exits when the master does not know it yet, so the slave start script loops with a 3 s retry. `[V]` behaviour seen in the slave log

**Protocol behaviour observed** `[V]` (`reference/rawcmd-drftpd.txt`)

- Banner `220 DrFTPD 4.0.12-git https://github.com/drftpd-ng/drftpd`; `SYST` → `215 UNIX system type.`
- **PRET is mandatory**: `PASV` without it → `500 You need to use a client supporting PRET (PRE Transfer) to use PASV`.
- **PASV/CPSV replies are multi-line**, and the address differs by transfer type:
  ```
  > PRET LIST            < 200 OK, planning to use master for upcoming LIST transfer
  > PASV                 < 227- Using master for upcoming transfer
                         < 227 Entering Passive Mode (10,213,77,31,197,178).
  > PRET STOR b.bin      < 200 OK, planning for upcoming upload
  > PASV                 < 227- Using slave1 for upcoming transfer
                         < 227 Entering Passive Mode (10,213,77,32,198,6).
  ```
  A client must parse the last line of a multi-line 227, and must expect the data address to be a **different host** from the control connection (the slave). Any "PASV address must equal control address" safety check has to be optional per site.
- `SSCN`, `SSCN ON`, `PROT P` on a plaintext control connection → `500 You are not on a secure channel`. (SSCN/PROT under TLS not captured; they are in FEAT.)
- `CPSV` works after PRET, same reply shape as PASV.
- `EPSV`, `EPRT`, `CCC`, `MFMT` → `502 Command not implemented.` `MODE Z` → `504`. `SITE CHMOD` → 502.
- `MLST /` → `250- Listing /` + `250 End`; `MLSD` without PRET → `503 Bad sequence of commands.`
- `STAT -l` → `213-STAT`, `total 0`, unix lines, `213 End of STAT`. `SITE XDUPE 3` → `200 Activated extended dupe mode 3.`
- `SITE WHO`, `SITE NEW`, `SITE SLAVES`, `SITE HELP` work; **`SITE INVITE` exists** as a real command here (answered `540 Command execution failed` with no IRC bot configured), unlike glftpd.
- `OPTS UTF8 ON` → `200 UTF8 set to on`; `CLNT x` → `200 Command okay`.

**What does not work yet**

- Smoke test (login, upload, download, list) against DrFTPD **fails at the upload**: `533 Requested action not taken. You must upload sfv first.` in plaintext, TLS 1.2 and TLS 1.3 alike. Cause: the zipscript plugin default `sfvfirst.required=true` with `sfvfirst.pathcheck=*` (only `/PRE/*`, `/REQUESTS/*`, `*/Subs/`, `*/Cover(s)/`, `/SPEEDTEST/*` are exempt; `allowedexts` exempts nfo/txt/jpg/diz/zip/… but not `.bin`). `[V]` zipscript.conf.dist read
- Fix applied in the start script and **verified in the final bring-up** (section 10): `config/plugins/zipscript.conf` with `sfvfirst.required=false`. `[V]` Alternative, untested: upload under `/REQUESTS/`, which is exempt. `[?]`
- A handful of FXP cells involving DrFTPD were then run, see section 10. The full matrix with DrFTPD has not been run.


---

## 4.4 (continuation of section 4) Full observed FXP matrix, five servers

All `[V]`: `tools/run-matrix.sh` from the client container, 300000-byte random file, TLS 1.3 on control and data, 190 of 200 cells recorded in `reference/matrix-from-*.txt`. The 10 missing cells are Pure-FTPd → vsftpd in the SSCN/CPSV modes (run cut short); neither server has SSCN or CPSV, so they can only be refusals.

Setup: **gl1 = glftpd 2.17 stock**, **gl2 = glftpd 2.17 with `SSL_CLEAN_SHUTDOWN 1`**, both with `deny_fxp_private no *`. ProFTPD `AllowForeignAddress on` + `NoSessionReuseRequired`; Pure-FTPd `-w`; vsftpd `pasv_promiscuous`/`port_promiscuous` + `require_ssl_reuse=NO`.

Each cell is "destination passive / source passive". `OK` = both 226 and size matches. `—` = command refused by that server (500), so the mode is unavailable. `426T` = receiver answered 426 **and the file is truncated**, while the sender answered 226.

**Plain FXP (no TLS): OK / OK for all 20 ordered pairs.**

**`PROT P` with neither SSCN nor CPSV: fails for all 20 ordered pairs** (glftpd 435, ProFTPD 425, Pure-FTPd/vsftpd drop the data connection; several cells only end by timeout, up to ~20 s).

**`PROT P` + SSCN ON sent to the active (PORT) side**

| src ↓ dst → | gl1 | gl2 | proftpd | pureftpd | vsftpd |
|---|---|---|---|---|---|
| gl1 (stock) | · | OK / OK | **426T** / OK | OK / — | **426T** / — |
| gl2 (clean shutdown) | OK / OK | · | OK / OK | OK / — | OK / — |
| proftpd | OK / OK | OK / OK | · | OK / — | **426T** / — |
| pureftpd | — / OK | — / OK | — / OK | · | not run (—) |
| vsftpd | — / OK | — / OK | — / OK | — / — | · |

**`PROT P` + SSCN ON sent to the passive (PASV) side**

| src ↓ dst → | gl1 | gl2 | proftpd | pureftpd | vsftpd |
|---|---|---|---|---|---|
| gl1 (stock) | · | OK / OK | OK / **426T** | — / OK | — / **426T** |
| gl2 (clean shutdown) | OK / OK | · | OK / OK | — / OK | — / OK |
| proftpd | OK / OK | OK / OK | · | — / OK | — / **426T** |
| pureftpd | OK / — | OK / — | OK / — | · | not run (—) |
| vsftpd | OK / — | OK / — | OK / — | — / — | · |

**`PROT P` + CPSV on the passive side**

| src ↓ dst → | gl1 | gl2 | proftpd | pureftpd | vsftpd |
|---|---|---|---|---|---|
| gl1 (stock) | · | OK / OK | — / **426T** | — / OK | — / **426T** |
| gl2 (clean shutdown) | OK / OK | · | — / OK | — / OK | — / OK |
| proftpd | OK / — | OK / — | · | — / — | — / — |
| pureftpd | OK / — | OK / — | — / — | · | not run (—) |
| vsftpd | OK / — | OK / — | — / — | — / — | · |

**Reading the tables**

1. Every successful TLS FXP has exactly one end in TLS-client role, and that end is always glftpd or ProFTPD. Pure-FTPd and vsftpd only ever work as the TLS-server end. Pure-FTPd ↔ vsftpd has no working TLS mode at all.
2. All `426T` cells share one shape: **the sender is the TLS client and the receiver is the TLS server**, the sender being stock glftpd or ProFTPD, the receiver ProFTPD or vsftpd.
   - stock glftpd → ProFTPD: `426 Transfer aborted. Data connection closed`, 294912 of 300000 bytes.
   - stock glftpd → vsftpd: `426 Failure reading network stream.`, 122880 of 300000 bytes.
   - ProFTPD (SSCN ON) → vsftpd: `426 Failure reading network stream.`, 114688 of 300000 bytes. The sender said `226 Transfer complete`.
   - Pure-FTPd as receiver tolerated the same senders (all OK).
   - glftpd with `SSL_CLEAN_SHUTDOWN 1` as sender is clean against every receiver.
3. The opposite orientation never truncated in this lab: **sender = TLS server, receiver = TLS client** was OK in every cell where it was possible.
4. Rule a client can apply: put the TLS-client role on the **receiving** server when that server supports SSCN (send it `SSCN ON`) or is the passive end and supports CPSV. Only fall back to client role on the sender when the receiver has neither, and then verify size.
5. **Cause, established later with LightFXP's own client (2026-11-29).** The same `426` and short file appeared on plain client uploads over TLS 1.3 to ProFTPD, vsftpd and DrFTPD, and went away when the client, after sending `close_notify`, kept reading until the server closed instead of dropping the socket. In TLS 1.3 the receiver sends session tickets after the handshake; a sender that never reads them closes a socket with unread data, the kernel answers with RST instead of FIN, and the RST discards what the receiver has not yet read. That is what glftpd's `SSL_CLEAN_SHUTDOWN 1` avoids, and why TLS 1.2 uploads were unaffected. The original note follows.
   Cause of the truncation is not established beyond "fixed by bidirectional TLS shutdown on the glftpd side"; glftpd's changelog links it to TLS 1.3 and OpenSSL issue 7948. Whether TLS 1.2 avoids it was not tested `[?]`. For ProFTPD → vsftpd no fix was tried `[?]`.

### 4.5 DrFTPD in the matrix (expectations written before the final check; observed cells are in section 10)

| Pair | Expectation | Tag |
|---|---|---|
| DrFTPD ↔ glftpd, plain | should work; client must send `PRET RETR/STOR f` to DrFTPD before `PASV`, and the data address is the slave's | `[?]` |
| DrFTPD ↔ glftpd, TLS | SSCN and CPSV are in DrFTPD's FEAT; glftpd 2.16 changelog documents a workaround for "upload errors from drftpd 4", so this pair is known to be touchy | `[?]` |
| DrFTPD ↔ ProFTPD/Pure-FTPd/vsftpd | plain should work if the other side accepts foreign addresses; TLS needs SSCN/CPSV on the DrFTPD side for Pure-FTPd/vsftpd | `[?]` |

---

## 5. Per-server feature table

All `[V]` from live probes this session unless tagged. Raw output: `reference/featprobe-*.txt`, `reference/rawcmd-drftpd.txt`, section 1.8 for glftpd.

### 5.1 Identification (for server-type detection)

| Server | 220 banner as configured in the lab | `SYST` | Other tells |
|---|---|---|---|
| glftpd 2.17 | `220 MY SITE NAME (glFTPd 2.17 [2.17] (39d7523) (Oct 20 2026) 64BiT Linux +TLS(OpenSSL 4.0.3 29 Sep 2026) +SSP +zlib-ng(2.3.3)) ready.` (site name from `sitename_long`; a `banner` file can replace it, so real sites often hide it) | `215 UNIX Type: L8` | FEAT has `CPSV`, `SSCN`, `CEPR`; login reply is a long `230-` art block; transfer end is `226- [Ul: …] [Dl: …]` + `226  [Section: …]`; `SITE STAT` answers with 226 |
| DrFTPD 4.0.12 | `220 DrFTPD 4.0.12-git https://github.com/drftpd-ng/drftpd` (`login_prompt` in perms.conf) | `215 UNIX system type.` | FEAT has `PRET`, `CPSV`, `SSCN`, `SITE XDUPE`, comma-separated `MLST` facts with `x.crc32`/`x.slaves`; PASV without PRET → `500 You need to use a client supporting PRET` |
| ProFTPD 1.3.8c | `220 ProFTPD Server (lab-proftpd) [10.213.77.21]` (`ServerIdent` changes it) | `215 UNIX Type: L8` | FEAT `211-Features:`; unknown command text `500 X not understood` |
| Pure-FTPd 1.0.50 | multi-line: `220---------- Welcome to Pure-FTPd [privsep] [TLS] ----------`, `220-You are user number 2 of 25 allowed.`, `220-Local time is now …` … | `215 UNIX Type: L8` | FEAT ends `211 End.` (with a dot) and lists `ESTA`, `ESTP`, `IDLE`, `PRET`; jokes in replies (`200 Zzz...`, `200 A L'HUILE`) |
| vsftpd 3.0.5 | `220 (vsFTPd 3.0.5)` | `215 UNIX Type: L8` | Tiny FEAT, `OPTS UTF8 ON` → `200 Always in UTF8 mode.`; unknown command text `500 Unknown command.` |
| legacy (ProFTPD) | `220 Legacy FTP server ready` (`ServerIdent on "…"`) | `215 UNIX Type: L8` | FEAT denied on port 21 |

Three of five answer `215 UNIX Type: L8`, so SYST alone cannot identify a daemon; use banner + FEAT shape + reply wording.

### 5.2 FEAT verbatim

glftpd 2.17: see 1.8.

DrFTPD 4.0.12-beta2 (plaintext session):
```
211-Extensions supported:
 MLST type*,x.crc32*,size*,modify*,unix.owner*,unix.group*,x.slaves*,x.xfertime*
 PRET
 CPSV
 SSCN
 NOOP
 CLNT
 AUTH TLS
 PBSZ
 SITE XDUPE
211 End
```
(MLST facts are separated by **commas**, not semicolons as RFC 3659 specifies.)

ProFTPD 1.3.8c with mod_tls, mod_site_misc, mod_copy, mod_deflate, mod_digest loaded (TLS session):
```
211-Features:
 AUTH TLS
 CCC
 CLNT
 CSID
 EPRT
 EPSV
 HASH CRC32;MD5;SHA-1*;SHA-256;SHA-512;
 HOST
 LANG en-US*
 MD5
 MDTM
 MFF modify;UNIX.group;UNIX.mode;
 MFMT
 MLST modify*;perm*;size*;type*;unique*;UNIX.group*;UNIX.groupname*;UNIX.mode*;UNIX.owner*;UNIX.ownername*;
 MODE Z
 PBSZ
 PROT
 RANG STREAM
 REST STREAM
 SITE COPY
 SITE MKDIR
 SITE RMDIR
 SITE SYMLINK
 SITE UTIME
 SIZE
 SSCN
 TVFS
 UTF8
 XCRC
 XMD5
 XSHA
 XSHA1
 XSHA256
 XSHA512
211 End
```

Pure-FTPd 1.0.50:
```
211-Extensions supported:
 UTF8
 EPRT
 IDLE
 MDTM
 SIZE
 MFMT
 REST STREAM
 MLST type*;size*;sizd*;modify*;UNIX.mode*;UNIX.uid*;UNIX.gid*;unique*;
 MLSD
 PRET
 AUTH TLS
 PBSZ
 PROT
 TVFS
 ESTA
 PASV
 EPSV
 ESTP
211 End.
```

vsftpd 3.0.5 (`ssl_enable=YES`, identical in plaintext and TLS sessions):
```
211-Features:
 EPRT
 EPSV
 MDTM
 PASV
 PBSZ
 PROT
 REST STREAM
 SIZE
 TVFS
211 End
```
(no `AUTH TLS`, no `UTF8` line, although both work.)

### 5.3 Feature matrix

`yes`/`no` are observed replies; the reply code is given where it is useful to a client.

| Feature | glftpd 2.17 | DrFTPD 4.0.12 | ProFTPD 1.3.8c | Pure-FTPd 1.0.50 | vsftpd 3.0.5 |
|---|---|---|---|---|---|
| PRET | no (500) | **required** before PASV/CPSV | no (500) | accepted, no-op (`200 Ready to proceed`) | no (500) |
| SSCN | yes; reply always `200 SSCN:CLIENT METHOD` | yes, but only after `PROT P` (`500 SSCN only works for encrypted transfers` before it; `500 You are not on a secure channel` without TLS); one unexplained refusal, section 10 | yes; reply reflects state | no | no |
| CPSV | yes | yes (after PRET) | no | no | no |
| XDUPE | `SITE XDUPE n` yes | `SITE XDUPE n` yes | no | no | no |
| STAT -l (list on control channel) | yes, `213-` … `213 End of Status`, has `total N` line | yes, `213-STAT` … `213 End of STAT` | yes, **`212-`** `Status of .:` … | yes, `213-STAT` … | yes, `213-Status follows:` … |
| LIST / NLST | yes | yes (PRET first) | yes | yes | yes |
| MLSD / MLST | no (500) | yes (comma-separated facts; MLSD needs PRET) | yes | yes | no (500) |
| MDTM query | yes | yes `[V]` FEAT lacks it but command exists (550 on missing file) | yes | yes | yes |
| Set mtime | none (no MFMT, no SITE UTIME; `MDTM <t> f` treated as filename) | `MFMT` → 502 | `MFMT` yes (`213 Modify=…; f`), `SITE UTIME` yes | `MFMT` yes (`213 UTIME OK`), `SITE UTIME` yes | **`MDTM <t> f`** sets it (`213 File modification time set.`); no MFMT |
| XCRC / XMD5 / XSHA1 / HASH | no | `XCRC` yes (command known; 550 on missing file) | all yes with mod_digest (`250-Computing CRC32 digest` / `250 8FA39FBC`; `HASH` → `213 SHA-1 0-4096 <hex> f`) | no | no |
| MODE Z | no (500) | no (504) | yes with mod_deflate (`200 OK`) | no (504) | no (504) |
| EPSV / EPRT | yes / yes, plus `CEPR` | **no / no (502)** | yes / yes | yes / yes | yes / yes |
| CCC | no (500) | no (502) | yes (`200 Clearing control channel protection`) | yes (`200 Control connection unencrypted`) | no (500) |
| CLNT | no (500) | yes | yes | no | no |
| OPTS UTF8 ON | 500 (unless `show_extension_utf8`) | 200 | 200 | 504, though FEAT lists UTF8 | `200 Always in UTF8 mode.` |
| REST STREAM | yes | yes | yes (also `RANG STREAM`) | yes | yes |
| SITE CHMOD | yes | 502 | yes | yes | yes |
| SITE WHO / NEW / DUPE | yes | yes (`SITE DUPE` listed in SITE HELP; WHO, NEW observed) | no | no | no |
| SITE INVITE | no (script add-on) | yes, built in | no | no | no |
| Server-side copy | no | not checked `[?]` | `SITE CPFR`/`CPTO` (mod_copy) | no | no |
| Explicit FTPS (AUTH TLS) | yes (also `AUTH SSL`) | yes | yes | yes | yes, **not advertised in FEAT** |
| Implicit FTPS | yes, `TLS_FTPS 1` on a second inetd service — login/transfer verified | not checked `[?]` | yes, `UseImplicitSSL` vhost — verified | no in this build | `implicit_ssl=YES` on a second process — configured, not re-verified `[?]` |
| TLS 1.3 / 1.2 | both verified | both verified (section 10) | both verified | both verified | both verified |
| TLS 1.0 / 1.1 | configurable (`TLS_MIN_PROTOCOL`), not tested `[?]` | not enabled by default | verified on the `legacy` instance with `@SECLEVEL=0` | not tested | not tested |
| Client data connection must resume control session | **no**; and glftpd did not resume when offered (`reused=False` on TLS 1.2 and 1.3) | not required; did not resume on uploads, resumed on downloads/listings (section 10) | **yes by default**; lab disables with `NoSessionReuseRequired`; resumes when offered (1.2 and 1.3) | not required with these settings; resumed on TLS 1.2, **not** on TLS 1.3 | **yes by default** (`require_ssl_reuse=YES`); lab sets NO; resumes when offered (1.2 and 1.3) |
| Accepts FXP by default | yes (`allow_fxp yes yes no *`) but 2.17 blocks private/loopback targets | yes unless `deny_upfxp`/`deny_dnfxp` | no (`AllowForeignAddress off`) | no (needs `-w`) | no (needs both `*_promiscuous`) |
| Ident lookup | yes, off with `-I 0` | yes, `ident.lookup.timeout` (default 2000 ms) | only with mod_ident loaded | not observed | no |

**TLS session reuse, what this means for the client**

- The only servers that *enforce* reuse are ProFTPD and vsftpd in their default configs, and they enforce it for ordinary client data connections. `[V]` docs + config; the enforcing defaults themselves were not exercised here because the lab disables them. **To test the client's resumption code, add a second ProFTPD or vsftpd instance with the default left on** (remove `NoSessionReuseRequired` / set `require_ssl_reuse=YES`). This is a gap in the current lab, listed in section 9.
- With TLS 1.3 "reuse" means presenting a ticket issued on the control connection. ProFTPD's source says tickets are handled for TLS 1.3 and both ProFTPD and vsftpd did resume a Python/OpenSSL client on TLS 1.3 here `[V]`. Whether rustls offers a control-connection ticket on a separate data connection in a way these servers accept is **not tested** and is the main TLS risk for the default backend `[?]`.
- glftpd never resumed the control session on a data connection in these runs. Its 2.17 changelog entry speaks of "peer-based data-channel TLS session caching", which may mean data-to-data resumption only `[?]`.


---

## 7. Other servers considered (not built)

| Server | Status | Recommendation | Tag |
|---|---|---|---|
| SFTPGo | `drakkan/sftpgo` on Docker Hub updated 2026-11-29 (edge tags), amd64/arm/v7/arm64/ppc64le; latest release v2.7.6 (2026-09-19); AGPL-3.0. Serves FTP/FTPS, SFTP and WebDAV from one process. | Optional extra as a modern Go FTP implementation with different reply wording. Not needed now that SFTP is covered by OpenSSH and S3 is out of scope. Its FXP/SSCN behaviour was not examined. | `[V]` Docker Hub + GitHub API / `[?]` behaviour |
| bftpd | In Debian; small, old-style daemon. | Possible extra "minimal server" fixture. Not built; its feature set and FXP behaviour are unverified. | `[M]` |
| Cuberite and other "scene daemons" | Cuberite is a Minecraft server, not an FTP daemon. The scene-style daemons that matter besides glftpd and DrFTPD are ioFTPD (Windows only) and RaidenFTPD (Windows) | Cannot be containerised on Linux; out of scope. | `[M]` |
| pyftpdlib-based "quirks" server | Python library where LIST formatting and replies can be overridden. | **Recommended next addition** for cases no real daemon here produces: DOS/IIS-style listings, a 227 reply with a wrong/private address, missing FEAT, odd multi-line replies, non-UTF-8 names. Design only, nothing built. | `[M]` |

## 8. Compose topology as it actually is

Directory: this directory (see its `README.md`). Compose project name `lfxplab`, one user-defined bridge network `lfxplab_lab`, subnet `10.213.77.0/24`, static addresses. No ports are published to the host.

| Service | Software | IP | Control ports | Passive range | Test login | Role in the test plan |
|---|---|---|---|---|---|---|
| `gl1` | glftpd 2.17, stock | 10.213.77.11 | 1337 (plain + AUTH TLS), 990 implicit | 50100-50149 | `tester`/`tester` (siteop), `glftpd`/`glftpd` | primary target; shows the truncation bug as TLS-client sender |
| `gl2` | glftpd 2.17, `SSL_CLEAN_SHUTDOWN 1` | 10.213.77.12 | 1337, 990 implicit | 50150-50199 | `tester`/`tester` (plain user), `glftpd`/`glftpd` | FXP peer for gl1; clean sender |
| `proftpd` | ProFTPD 1.3.8c | 10.213.77.21 | 21 (plain + AUTH TLS), 990 implicit | 50300-50349 | `tester`/`tester` | full RFC 3659 feature set, SSCN without CPSV, CCC, MODE Z, checksums |
| `pureftpd` | Pure-FTPd 1.0.50 | 10.213.77.22 | 21 (plain + AUTH TLS) | 50400-50449 | `tester`/`tester` | FXP-capable without SSCN/CPSV, PRET no-op, slow login |
| `vsftpd` | vsftpd 3.0.5 | 10.213.77.23 | 21 (plain + AUTH TLS), 990 implicit | 50500-50549 | `tester`/`tester` | LIST-only server, FEAT without AUTH TLS, strict TLS receiver |
| `drftpd` | DrFTPD 4.0.12-beta2 master | 10.213.77.31 | 2121 (plain + AUTH TLS) | 50600-50624 (listings) | `drftpd`/`drftpd` | PRET-mandatory server, multi-line 227 |
| `drftpd-slave` | DrFTPD slave `slave1` | 10.213.77.32 | none for clients (connects to master:1099) | 50650-50699 (file data) | n/a | data address differs from control address |
| `legacy` | ProFTPD 1.3.8c, `@SECLEVEL=0` | 10.213.77.51 | 21 TLS 1.0/1.1 only, no FEAT; 990 implicit TLS 1.0; 2121 TLS 1.2 RSA+CBC only | 50700-50749 | `tester`/`tester` | OpenSSL-backend path; FXP refused |
| `sftp` | OpenSSH 10.0p2 | 10.213.77.61 | 22 | n/a | `tester`/`tester`, or key `certs/ssh/client_ed25519` | SFTP |
| `client` (profile `tools`) | Debian + python3, openssh-client, curl | 10.213.77.5 | n/a | n/a | n/a | runs `tools/*.py` inside the network |

Passive ranges do not overlap, so the whole lab could later be published on one host address if wanted (it then needs `pasv_addr`/`MasqueradeAddress`/`-P`/`pasv_address` set per server, see 9.1).

Shared fixtures: `certs/` holds a throwaway RSA-2048 test CA (`ca.crt`, `ca.key`), one server cert per service with SANs for the service name, `<name>.lab.test`, `localhost`, its static IP and 127.0.0.1, a `<name>.pem` bundle (key + cert + CA) for glftpd and Pure-FTPd, and the SSH host/client keys. `gen-certs.sh` recreates all of it with plain `openssl` and `ssh-keygen`. **These keys are test material and must never be used anywhere else.** I used `openssl` rather than `step` to avoid another dependency; `[M]` `step` would work equally.

### 8.1 Bring-up from a clean checkout

```
cd lab
./gen-certs.sh                       # only if certs/ is absent; --force regenerates everything
docker compose build                 # fetches: debian:13-slim, amazoncorretto:17-alpine3.19, Debian/Alpine packages,
                                     #   the glftpd tarball, the DrFTPD git tag + its Maven dependencies
docker compose up -d --wait          # 9 services; DrFTPD needs ~30 s before its slave is online
docker compose run --rm client python3 /tools/smoke.py            # login/upload/download/list on every FTP(S) endpoint
docker compose run --rm client python3 /tools/fxp.py gl1 gl2 sscn-act     # one FXP with full transcript
docker compose run --rm client /tools/run-matrix.sh               # whole FXP matrix -> results/matrix-from-*.txt
docker compose down                  # removes containers and the network, keeps images
```

Everything fetched at build time:

| What | Where from | Pin |
|---|---|---|
| glftpd 2.17 Linux x64 | `https://glftpd.io/files/glftpd-LNX-2.17_4.0.3_x64.tgz` | sha256 `42c1f8ee605b7a8fc8352311616049a0d0349c64d7a2880fc13ce903d014056b` (computed locally on the downloaded file), sha512 `34d3a83b…77e452bb` (published on glftpd.io and matching). Both are checked in `glftpd/Dockerfile` (`ADD --checksum` + `sha512sum -c`). |
| DrFTPD source | `https://github.com/drftpd-ng/drftpd.git`, tag `4.0.12-beta2` (build arg `DRFTPD_REF`) | git tag only; Maven dependencies are unpinned beyond the project's own POMs |
| Base images | `debian:13-slim`, `amazoncorretto:17-alpine3.19` | tags, not digests |
| Debian packages | `xinetd`, `openssl`, `procps`, `proftpd-core`, `proftpd-mod-crypto`, `pure-ftpd`, `vsftpd`, `openssh-server`, `python3`, `openssh-client`, `curl` | whatever trixie ships at build time |
| Alpine packages | `git`, `maven`, `openssl`, `mediainfo` | unpinned |

A mirror for the glftpd tarball is mentioned in the silv3rr compose file (`glftpd.top`) `[V]` seen in that file, not tried. For CI it is safer to cache the tarball in the project's own artifact store, since glftpd.io is a single small site; the LICENSE permits binary redistribution with its notice.

## 9. Gotchas and open risks

### 9.1 Docker gotchas (all observed this session unless tagged)

1. **glftpd 2.17 refuses FXP to RFC 1918 addresses by default.** `deny_fxp_private no *` and `deny_fxp_loopback no *` are required in any container network.
2. **glftpd ident + reverse DNS**: 19 s to the banner without `-I 0 -n 0`. DrFTPD has the same class of delay (`ident.lookup.timeout`, default 2000 ms).
3. **xinetd limits**: xinetd's default connection-rate limiter can pause a service under a burst of test connections `[M]`; the lab config sets `cps = 0 0`, `instances = UNLIMITED`, `per_source = UNLIMITED`. The silv3rr compose file also pins `ulimits: nofile: 1024` for xinetd `[V]` seen there; with this host's limit of 65536 xinetd started fine without it, but on hosts with a very large `nofile` limit xinetd is known to be slow to start `[M]`.
4. **glftpd needs device nodes inside its chroot** (`mknod` at container start) and does `chroot()`. Docker's default capabilities were sufficient. A rootless or `cap_drop: ALL` setup will break it `[?]`.
5. **Pure-FTPd (Debian) needs `cap_add: [SYS_NICE, DAC_READ_SEARCH]`**, otherwise silent exit 252.
6. **vsftpd**: config file must be root-owned (silent exit 2 from a bind mount), must not run as PID 1 (`init: true`), `seccomp_sandbox=NO`.
7. **ProFTPD (Debian)**: modules must be loaded explicitly in a hand-written config.
8. **DrFTPD**: public image is not pullable, so a Maven build is part of `docker compose build` (slow first time, needs network). The slave has to be registered on the master before it can connect.
9. **Host firewall**: on this machine connections from containers to the host were dropped (active-mode LIST from a host-side client to glftpd timed out with `425 Can't build data connection (timeout)`, and the ident probe to the host timed out). Run the client under test **inside the lab network** for active mode and FXP; host-side access is fine for passive mode only.
10. **PASV addresses**: inside the network every server reported its own container IP without any `pasv_addr`-style setting. Publishing ports to the host (or Docker Desktop on macOS/Windows, where container IPs are not routable from the host `[M]`) requires per-server advertised-address settings and breaks FXP between the servers unless the addresses are conditional (glftpd `ifip … pasv_addr`). Keep the lab unpublished and put the test runner in the network.
11. **Static IPs are needed** because FXP `PORT` arguments, cert SANs and glftpd IP masks all refer to addresses. The subnet `10.213.77.0/24` was picked to avoid the networks already present on this host; change it in `compose.yml`, `tools/servers.py`, `gen-certs.sh` and the DrFTPD mask together.
12. **Healthchecks** are plain TCP connects. For glftpd each one spawns a glftpd process via xinetd, which is cheap but shows up in its logs.
14. **DrFTPD master crashes if a client connects during its bootstrap.** Observed on 4.0.12-beta2: `java.util.ConcurrentModificationException` at `HostMaskCollection.getMatchingMasks` (`Master.java:315`), exit status 1, when a connection arrives while the start script is still sending `SITE ADDIP`/`SITE SLAVE ... ADDMASK`. A plain TCP healthcheck is enough to trigger it. The start script therefore writes `logs/bootstrap.done` when it has finished and the healthcheck opens no connection before that file exists. This is an upstream race, not something a client can avoid on its own.
13. **State is not persisted**: no volumes, so users, uploaded files and DrFTPD's user database are recreated on each `up`. That is intended for tests; glftpd's `dupe_check 7` therefore never carries over between runs, but **within a run re-uploading the same filename to glftpd can be refused as a dupe** `[M]` (the tools use unique names).

### 9.2 Deliberately awkward configurations already available, and missing ones

| Compatibility case | Covered by | Status |
|---|---|---|
| TLS 1.0/1.1-only server | `legacy:21`, `legacy:990` | built, verified |
| TLS 1.2 with no ECDHE/AEAD | `legacy:2121` | built, verified with OpenSSL client; rustls is turned away with the alert `HandshakeFailure` (ports 21 and 990: `ProtocolVersion`), which is what a DrFTPD on an old Java does too: the client tells these apart from other failures and offers the OpenSSL backend |
| SHA-1 signed certificate | `legacy` | built |
| Server without FEAT | `legacy:21` (`<Limit FEAT> DenyAll`) | verified: `550 FEAT: Operation not permitted` |
| FEAT that omits AUTH TLS though TLS works | `vsftpd` | verified |
| LIST-only server (no MLSD) | `vsftpd`, `gl1`/`gl2` | verified |
| PRET mandatory, multi-line 227, data host ≠ control host | `drftpd` | verified at command level; transfers not yet |
| Server that rejects FXP | `legacy` (ProFTPD default `AllowForeignAddress off`) | by default config, not exercised `[?]` |
| Server that rejects only passive-side FXP | vsftpd with `pasv_promiscuous=NO`, `port_promiscuous=YES`; or glftpd `allow_fxp yes no no *` (upload-side) | not built `[?]` |
| Session reuse required on data connections | ProFTPD without `NoSessionReuseRequired`, vsftpd `require_ssl_reuse=YES` | **not built**; needs a second instance or a `legacy`-style vhost |
| TLS required (plaintext login refused) | DrFTPD default (`530 USE SECURE CONNECTION`), glftpd `userrejectinsecure *`, Pure-FTPd `-Y 2`, ProFTPD `TLSRequired on` | seen on DrFTPD before the lab relaxed it; no dedicated instance |
| DOS/IIS-style listing | none | not built; needs the pyftpdlib quirks server (ProFTPD/vsftpd/glftpd cannot emit it `[M]`) |
| Non-UTF-8 filenames | any Linux server: create Latin-1 named files in the data dir at start; glftpd additionally needs its `path-filter` relaxed | not built |
| Login limit reached | glftpd stock account `glftpd` (`LOGINS 2`): third login → `530 Sorry, your account is restricted to 2 simultaneous logins.` | observed |

### 9.3 Open risks

1. **DrFTPD is only partly covered.** Login, upload, download and LIST work (plain, TLS 1.2, TLS 1.3) and eight FXP cells were run (section 10), but not the full matrix, and one `SSCN ON` refusal is unexplained. Its version is a beta from one week ago; the last stable tag is from 2023.
2. **Tail truncation in TLS FXP** (section 4.2/4.4) is real and silent on the sending side. The client must treat receiver 226 + SIZE match as the success criterion. The root cause was not analysed; TLS 1.2 behaviour and the ProFTPD → vsftpd case are untested.
3. **rustls was not part of any test.** Everything here was driven by Python/OpenSSL. Unknowns: TLS 1.3 ticket-based resumption on data connections as ProFTPD/vsftpd defaults demand it, and the exact failure rustls produces against `legacy:2121`.
4. **glftpd distribution**: single upstream site, closed source, amd64-only at 2.17. A new release can change behaviour without source to diff (2.17 itself changed FXP defaults). Pin the checksum, cache the tarball, and re-run the probe scripts on every bump.
5. **Session-reuse enforcement, strict-FXP and DOS-listing fixtures are missing** (9.2).
6. **Version drift**: ProFTPD, Pure-FTPd and vsftpd are Debian 13's versions, one or two upstream releases behind (ProFTPD 1.3.9f, Pure-FTPd 1.0.54). Behaviour recorded here is for the Debian builds.
7. **Still unverified after the final bring-up**: SFTP password login (key login was tested earlier, SFTP was not part of the final smoke run), `gen-certs.sh` (written from the commands used, never executed as a script), and `featprobe.py` after its last edit (compiles, not re-run).
8. Things I did not look at at all: IPv6 (EPSV/EPRT over v6, glftpd `CEPR`), `MODE Z` transfers, `CCC` followed by transfers, resume (`REST`) during FXP, ASCII mode, glftpd with pzs-ng (zipscript output inside 226 replies), bouncers (`IDNT`).


---

## 10. Final verification (clean bring-up after all edits)

Run once at the end, with the lab directory exactly as delivered: `docker compose down`, `docker compose build`, `docker compose up -d --wait`, then the tools from the `client` service. Output: `reference/final-check.txt`. All `[V]`.

**Build and start**

- `docker compose build` succeeded for all images, including glftpd fetched at build time through `ADD --checksum=sha256:…` plus the sha512 check.
- `docker compose up -d --wait` returned with **all nine services running and every healthcheck healthy** (`drftpd-slave` has no healthcheck).

**`tools/smoke.py` (login, STOR, RETR with byte compare, LIST), exit status 0**

| Server | Plain | Explicit TLS 1.2 | Explicit TLS 1.3 | Implicit | Client session resumed on data connection |
|---|---|---|---|---|---|
| gl1 | OK | OK | OK | OK (990) | no (1.2 and 1.3) |
| gl2 | OK | OK | OK | OK (990) | no |
| proftpd | OK | OK | OK | OK (990) | yes (1.2 and 1.3) |
| pureftpd | OK | OK (`ECDHE-RSA-CHACHA20-POLY1305`) | OK | n/a | yes on 1.2, no on 1.3 |
| vsftpd | OK | OK | OK | **OK (990)** | yes (1.2 and 1.3) |
| drftpd | **OK** | **OK** | **OK** | n/a | upload: no; download and LIST: yes (both versions) |
| legacy | n/a | TLS 1.0 OK, TLS 1.1 OK; TLS ≥ 1.2 client rejected as intended (`tlsv1 alert protocol version`) | n/a | TLS 1.0 OK (990) | yes |

TLS 1.2 suites negotiated were `ECDHE-RSA-AES256-GCM-SHA384` everywhere except Pure-FTPd; TLS 1.3 was `TLS_AES_256_GCM_SHA384` everywhere.

Additional facts captured in this run:

- `legacy:21`: banner `220 Legacy FTP server ready`, `FEAT` → `550 FEAT: Operation not permitted`, `SYST` → `215 UNIX Type: L8`.
- DrFTPD under TLS: `SSCN`, `SSCN ON`, `SSCN OFF` sent **before `PROT P`** all return `500 SSCN only works for encrypted transfers`; `PROT P` → `200 Command okay`. So against DrFTPD the order must be `PBSZ 0`, `PROT P`, then `SSCN ON`.
- DrFTPD does not resume the client's TLS session on uploads but does on downloads and listings.

**FXP cells involving DrFTPD (TLS 1.3 where TLS is used; PRET sent to DrFTPD before PASV/CPSV)**

| Transfer | Mode | Result |
|---|---|---|
| gl1 → drftpd | plain, drftpd passive | OK |
| drftpd → gl1 | plain, gl1 passive | OK |
| gl1 (stock) → drftpd | `SSCN ON` to gl1 (sender is TLS client), drftpd passive | **FAIL**: drftpd `426 Connection closed; transfer aborted.`, file absent afterwards |
| gl2 (clean shutdown) → drftpd | `SSCN ON` to gl2, drftpd passive | OK |
| gl1 (stock) → drftpd | `CPSV` to drftpd (receiver is TLS client) | OK |
| gl2 → drftpd | `CPSV` to gl2 (sender passive, TLS client) | OK |
| drftpd → gl2 | `CPSV` to drftpd (sender passive, TLS client) | OK |
| drftpd → gl2 | `SSCN ON` to drftpd as active side, after `PROT P` | **refused** by drftpd; reply text not captured, cause unknown `[?]` |

This fits the pattern of section 4.4: stock glftpd as TLS-client sender breaks against a third receiver (now ProFTPD, vsftpd and DrFTPD; only Pure-FTPd tolerated it), and `SSL_CLEAN_SHUTDOWN 1` or giving the client role to the receiver avoids it.

**Clean-up**

`docker compose down` removed all `lfxplab-*` containers and the `lfxplab_lab` network (verified: none left). Images kept for the port: `lfxplab-glftpd:2.17`, `lfxplab-proftpd:deb13`, `lfxplab-pureftpd:deb13`, `lfxplab-vsftpd:deb13`, `lfxplab-sftp:deb13`, `lfxplab-client:deb13`, `lfxplab-drftpd-master:4.0.12-beta2`, `lfxplab-drftpd-slave:4.0.12-beta2`. No other Docker object on the machine was touched.

## 6. Findings made while testing the queue (2026-11-30)

Observed with LightFXP's own engine, through `cargo xtask lab test`.

- **A folder that does not exist lists as empty.** Asked to list a path that
  is not there (`LIST -al /nowhere`, or `STAT -l /nowhere` on glftpd), all of
  glftpd, ProFTPD, Pure-FTPd and vsftpd answer with success and no entries.
  A successful listing therefore says nothing about whether a folder exists.
  The engine makes the folder first (`MKD`) and lists it only if that is
  refused.
- **glftpd refuses text uploads.** `STOR` after `TYPE A` is answered with
  `553 Error: upload in ASCII mode is not allowed!`. With the usual ASCII
  list, every `.sfv` and `.nfo` of a release would fail. The engine sends the
  file again in binary and uses binary for the rest of the connection. This
  is what FlashFXP's "Use smart mode handling when auto is selected" is
  taken to mean; the help does not say.
- **`ABOR` leaves all four servers usable.** After a download is cut by
  closing the data connection and sending `ABOR`, glftpd, ProFTPD, Pure-FTPd
  and vsftpd all answer the next command on the same control connection, and
  `REST` then continues the file correctly.
- **glftpd's X-DUPE names the folder's other files.** With `SITE XDUPE 3`
  set at login, the refusal of a duplicate upload lists the files of that
  folder the site already has, so the rest of the release need not be tried.
- **`MFMT` on ProFTPD** sets the date, and `MDTM` reads the same value back.

## 7. Proxies and TLS session reuse (2026-11-30)

**The `proxy` service** (10.213.77.71) runs five proxies, all real software:

| Port | What | Software | Observed |
|---|---|---|---|
| 1080 | SOCKS 4, 4a, 5, no authentication | OpenSSH `ssh -D` | Resolves names itself. When it cannot reach the target it closes the connection without a SOCKS reply. No `BIND`. |
| 1081 | SOCKS 5, user name and password | microsocks | Refuses clients that do not offer the password method, and wrong passwords. No `BIND`. |
| 8888 | HTTP `CONNECT`, open | tinyproxy | Any port. |
| 8889 | HTTP `CONNECT`, Basic authentication | tinyproxy | Wrong or missing credentials get `401 Unauthorized`, not the `407` the standard gives a proxy. |
| 2121 | FTP proxy | proxy-suite ftp-proxy | `USER user@host:port` (FlashFXP's type 12). Rewrites `PASV` replies to its own address and relays the data. |

FTPS works inside all four tunnels. It cannot work through the FTP proxy, which has to read the dialogue.

**TLS session reuse.** vsftpd (`require_ssl_reuse=YES`, its default) and ProFTPD (without
`NoSessionReuseRequired`, its default) refuse a data connection that does not resume the control
connection's TLS session. The main listeners have that off because FXP needs it off; port **2121**
of each now has it on. Nine data connections in a row are accepted on both, with TLS 1.3 and 1.2.

Where nothing insists, what happens over nine data connections (uploads, listings, downloads):

| Server | TLS 1.3 | TLS 1.2 |
|---|---|---|
| ProFTPD | all resumed | all resumed |
| vsftpd | all resumed | all resumed |
| glftpd | the first four not resumed, then all | the first two not resumed, then all |
| Pure-FTPd | none resumed | not recorded |

## 8. MODE Z (2026-11-30)

Only ProFTPD (mod_deflate) compresses; glftpd, Pure-FTPd and vsftpd refuse `MODE Z` (500 or 504).

- Uploads, downloads and listings work compressed, in the clear and under TLS, and `REST` offsets
  are those of the uncompressed file. `OPTS MODE Z LEVEL n` is accepted.
- **ProFTPD aborts a compressed upload that expands enormously.** Two megabytes of the same nine
  bytes repeated (about 1000:1) end with `451 Transfer aborted. Input/output error` after exactly
  393 216 bytes have been stored, at every compression level. Data that compresses about 2:1, as
  text does, uploads without trouble. Downloads of the same file compress fine. The engine sends a
  file that fails this way again without compression and stops compressing on that connection.
- **Between two ProFTPD listeners compressed data is slow**: about 75 KB/s on the lab's virtual
  network, 300 KB in 4.8 s, whichever side listens. With encryption between the servers as well
  (`SSCN`), a 300 KB transfer had not finished after 90 s. Compressed site-to-site transfers are
  therefore tested only without encryption, and are off unless both sites ask for them.
- A `MODE`, `TYPE`, `PROT` or `SSCN` typed as a raw command changes the server's state behind the
  session's back; the session now follows what was typed.


## 9. SFTP (2026-11-30)

Two OpenSSH 10 servers in the `sftp` container. Port **22**: password or public key, defaults
otherwise, everyone locked into `/srv/sftp` with nothing but SFTP. Port **2222**: the password is
asked only as keyboard-interactive (through PAM), the CBC ciphers are on, the SHA-1 MACs are the
only ones accepted, and the user `shell`/`shell` has a shell and no chroot.

- **sshd drops and then shuts out a client that connects a lot or fails to log in.** With its
  defaults (`MaxStartups 10:30:100`, `PerSourcePenalties` on) eighteen tests at once lost four
  connections with a bare disconnect before the key exchange. Both lab servers have
  `MaxStartups 200` and `PerSourcePenalties no`. Against a real server this is why a refused
  login is never tried again by itself.
- The host key presented to this client is the Ed25519 one
  (`SHA256:SFRTL3Jq2+19s2qDUmMaInj8aGeERQYsraLCD/VTFbQ`); the RSA one is offered too but not chosen.
- OpenSSH's defaults refuse a client that offers only a CBC cipher. `hmac-sha1` and
  `hmac-sha1-etm@openssh.com` are still accepted by default.
- With a cipher that authenticates by itself (ChaCha20-Poly1305, AES-GCM) no MAC has to be in
  common: such a connection reaches port 2222 while offering only SHA-2 MACs.
- `3des-cbc`, Blowfish, CAST, Arcfour and the MD5 and RIPEMD MACs of FlashFXP's lists do not exist in
  the SSH library and cannot be chosen. `none` exists in the library and is never offered.
- Keyboard-interactive needs `UsePAM yes`, and in a container PAM's `pam_loginuid` must be made
  optional or every login fails.
- A custom SFTP server (`/usr/lib/openssh/sftp-server` started as a command) works for a user with
  a shell; a user under `ForceCommand internal-sftp` gets the built-in one whatever is asked.
- 40 MB go up in about half a second and down in under a second (debug build, same machine).
- **glftpd runs out of passive ports.** After a download or a listing the port it listened on stays
  unusable for a minute (the connection it closed is in `TIME_WAIT`, and glftpd binds without
  `SO_REUSEADDR`), and `PASV` answers `425 Can't open passive connection: Address already in use`.
  With `pasv_ports 50100-50149` three runs of the SFTP tests within a minute used all fifty: every
  `PASV` failed for the rest of that minute, however often it was asked. The two glftpd of the lab
  now have a thousand ports each (51000-51999 and 52000-52999). The session asks again a few times
  on 425, which helps when only the port just tried is busy, and cannot help a site that has
  really run out.
- **A relay whose target gives up must close its end at once.** Otherwise the source goes on
  writing into a pipe nobody reads and only its idle timeout (60 s) ends the transfer, with the
  source's connection declared lost.

## 10. glftpd's `!user` login (2026-11-30)

An account with `num_logins 1` and one connection open:

- A second login is refused with `530 Sorry, your account is restricted to 1 simultaneous logins.`
- Logging in as `!user` drops the account's connections that are **idle**, not dead in any other
  sense: `230- Killed 1 (idle 2 sec) out of 1 connection.` and the login goes through. A connection
  left alone for about a second and a half was killed; one that had sent a command 200 ms earlier
  was not. Another pane, or another program, left connected with the same account is what gets
  dropped.
- With nothing idle the answer is `230- No dead connections found.` followed by
  `530 Sorry, ...`: two codes in one reply. A reader that follows RFC 959 waits for a `230 ` line
  that never comes, and glftpd then hangs up. LightFXP reports the first refusal.
- glftpd hangs up, without a reply, on the login of an account created a few milliseconds earlier.

