# FTP/FXP test lab

Docker Compose lab with real FTP daemons for integration tests: FTP, explicit and implicit FTPS, site-to-site (FXP)
transfers plain and TLS-protected, one SFTP server, one deliberately legacy FTPS server.
Findings, observed protocol behaviour and the FXP matrix are in [NOTES.md](NOTES.md).

Everything here is test material. Passwords are throwaway and public. The CA, the server certificates and the
SSH keys are generated locally by `gen-certs.sh` into `certs/`, which is not committed; never use them elsewhere.

## Services

| Service | Software | IP | Ports | Passive | Login |
|---|---|---|---|---|---|
| gl1 | glftpd 2.17 (stock) | 10.213.77.11 | 1337, 990 implicit | 50100-50149 | tester/tester (siteop), glftpd/glftpd |
| gl2 | glftpd 2.17 (`SSL_CLEAN_SHUTDOWN 1`) | 10.213.77.12 | 1337, 990 implicit | 50150-50199 | tester/tester, glftpd/glftpd |
| proftpd | ProFTPD 1.3.8c | 10.213.77.21 | 21, 990 implicit | 50300-50349 | tester/tester |
| pureftpd | Pure-FTPd 1.0.50 | 10.213.77.22 | 21 | 50400-50449 | tester/tester |
| vsftpd | vsftpd 3.0.5 | 10.213.77.23 | 21, 990 implicit | 50500-50549 | tester/tester |
| drftpd | DrFTPD 4.0.12-beta2 master | 10.213.77.31 | 2121 | 50600-50624 | drftpd/drftpd |
| drftpd-slave | DrFTPD slave `slave1` | 10.213.77.32 | - | 50650-50699 | - |
| legacy | ProFTPD, TLS 1.0/1.1 only | 10.213.77.51 | 21, 990 implicit, 2121 (TLS 1.2 RSA+CBC) | 50700-50749 | tester/tester |
| sftp | OpenSSH 10 | 10.213.77.61 | 22 | - | tester/tester or `certs/ssh/client_ed25519` |
| client (profile `tools`) | python3 test client | 10.213.77.5 | - | - | - |

Network `lfxplab_lab`, 10.213.77.0/24. Nothing is published to the host.

## Commands

```
./gen-certs.sh                                   # once, creates certs/ (--force regenerates all)
docker compose build                             # downloads glftpd (pinned by checksum) and builds DrFTPD from source
docker compose up -d --wait
docker compose run --rm client python3 /lab/tools/smoke.py
docker compose run --rm client python3 /lab/tools/fxp.py gl1 gl2 sscn-act
docker compose run --rm client python3 /lab/tools/rawcmd.py gl1 --tls FEAT "SITE WHO"
docker compose run --rm client /lab/tools/run-matrix.sh "gl1 gl2 proftpd pureftpd vsftpd"
docker compose down
```

`VFAIL=1` makes `matrix.py` print the transcript of failed cells. `FTP_TIMEOUT` (seconds, default 12) is the
reply timeout of the tools; use 18 or more for cells that are expected to fail, glftpd reports them after 15 s.

## Files

| Path | Purpose |
|---|---|
| `compose.yml` | all services, static IPs, healthchecks |
| `gen-certs.sh` | test CA, server certificates (`legacy` is SHA-1 signed on purpose), SSH host and client keys |
| `certs/` | generated test material (git-ignored), mounted read-only into every service |
| `glftpd/Dockerfile` | glftpd from the official tarball: `https://glftpd.io/files/glftpd-LNX-2.17_4.0.3_x64.tgz`, sha256 `42c1f8ee605b7a8fc8352311616049a0d0349c64d7a2880fc13ce903d014056b` |
| `glftpd/entrypoint.sh` | device nodes, config assembly, users (PBKDF2-SHA1 hash from compose), implicit-FTPS config, xinetd |
| `glftpd/xinetd.conf` | services on 1337 (explicit) and 990 (implicit), no connection-rate limits |
| `deb/Dockerfile` | generic Debian 13 image, packages chosen by the `PKGS` build arg (proftpd, pure-ftpd, vsftpd, openssh-server, client) |
| `drftpd/Dockerfile` | DrFTPD master and slave built from the upstream git tag (`DRFTPD_REF`) |
| (glftpd.conf) | not in the repository: the entrypoint takes the default shipped in the tarball, changes `CERT_FILE` and `max_users`, and appends the per-instance lines from `GL_EXTRA_CONF` |
| `conf/proftpd.conf`, `conf/proftpd-legacy.conf`, `conf/proftpd-start.sh` | ProFTPD normal and legacy instances |
| `conf/pureftpd-start.sh` | Pure-FTPd user creation and command line |
| `conf/vsftpd.conf`, `conf/vsftpd-start.sh` | vsftpd explicit listener plus a second process for implicit FTPS |
| `conf/drftpd-master-start.sh`, `conf/drftpd-slave-start.sh` | DrFTPD config, keystore, slave registration |
| `conf/sshd_config`, `conf/sftp-start.sh` | SFTP-only OpenSSH |
| `tools/servers.py` | server registry used by all tools |
| `tools/ftpraw.py` | minimal raw-socket FTP/FTPS client that records the command/reply transcript |
| `tools/fxp.py` | one FXP transfer: `fxp.py SRC DST [plain|ctrl|none|sscn-act|sscn-pasv|cpsv] [dst|src]` |
| `tools/matrix.py`, `tools/run-matrix.sh` | FXP matrix over a list of servers |
| `tools/smoke.py` | login, upload, download, list on every FTP(S) endpoint |
| `tools/rawcmd.py` | send arbitrary commands and print the replies |
| `tools/featprobe.py` | FEAT and optional-command probe (ftplib based) |
| `reference/` | output captured on 2026-11-29 and referenced by the notes (`final-check.txt` is the last full run) |
| `results/` | output of your own runs (git-ignored) |

## Known state (2026-11-29)

A clean `build` + `up -d --wait` brought all nine services up healthy and `tools/smoke.py` passed on every
FTP(S) endpoint (`reference/final-check.txt`). FXP: the five-server matrix is in `reference/matrix-from-*.txt`;
only eight cells involving DrFTPD were run. Not verified: SFTP password login, `featprobe.py` after its last edit.

## Test file sizes

The tools transfer files of 50 to 300 KB. Larger fixtures are generated on demand and capped at about 90 MB;
nothing large is committed.

## Third-party software

No third-party binaries or sources are stored here. `docker compose build` downloads glftpd (closed source,
redistributable in binary form under the LICENSE in its tarball) pinned by checksum, and builds DrFTPD (GPL-2.0)
from its upstream git tag. The other servers are Debian 13 packages.
