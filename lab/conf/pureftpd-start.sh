#!/bin/sh
set -eu
groupadd -g 1000 ftpgroup 2>/dev/null || true; useradd -u 1000 -g 1000 -d /srv/ftp -s /usr/sbin/nologin ftpuser 2>/dev/null || true
mkdir -p /srv/ftp /etc/pure-ftpd; chown 1000:1000 /srv/ftp
printf 'tester\ntester\n' | pure-pw useradd tester -u ftpuser -d /srv/ftp -f /etc/pure-ftpd/pureftpd.passwd -m -F /etc/pure-ftpd/pureftpd.pdb >/dev/null
install -m 600 /lab/certs/pureftpd.pem /etc/ssl/private/pure-ftpd.pem
# -w = FXP for authenticated users, -Y 1 = TLS optional, -p passive range, -E no anon, -j create homedir, -H no DNS
exec pure-ftpd -l puredb:/etc/pure-ftpd/pureftpd.pdb -E -H -j -w -Y 1 -p 50400:50449 -S 21 ${PURE_EXTRA:-}
