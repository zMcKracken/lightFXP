#!/bin/sh
# usage: proftpd-start.sh [config-name] [cert-name]   (defaults: proftpd.conf, proftpd)
set -eu
CONF="${1:-proftpd.conf}"; CERT="${2:-proftpd}"
mkdir -p /srv/ftp /var/log/proftpd /run/proftpd; chown 1000:1000 /srv/ftp
install -m 600 "/lab/certs/${CERT}.key" "/etc/proftpd/${CERT}.key"
printf 'tester\n' | ftpasswd --passwd --file=/etc/proftpd/ftpd.passwd --name=tester --uid=1000 --gid=1000 --home=/srv/ftp --shell=/bin/false --stdin >/dev/null
chmod 600 /etc/proftpd/ftpd.passwd
exec proftpd -n -c "/lab/conf/${CONF}"
