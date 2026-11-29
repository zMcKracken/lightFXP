#!/bin/sh
# DrFTPD master: lab config on top of the shipped .dist defaults, lab TLS cert as PKCS12 keystore, one-time bootstrap of slave + IP masks.
set -eu
cd /home/drftpd/master
rm -f logs/bootstrap.done
[ -f config/master.conf ] || sed 's/^ident.lookup.timeout=.*/ident.lookup.timeout=200/' config/master.conf.dist > config/master.conf
# DrFTPD's default is TLS-only (userrejectinsecure *, denydiruncrypted *, denydatauncrypted *); the lab allows plaintext too
[ -f config/perms.conf ] || { sed -e 's/^userrejectinsecure .*/userrejectinsecure      !*/' -e 's/^denydiruncrypted .*/denydiruncrypted        !*/' \
      -e 's/^denydatauncrypted .*/denydatauncrypted       !*/' config/perms.conf.dist; echo "pasv_ports ${DRFTPD_PASV_PORTS:-50600-50624}"; } > config/perms.conf
# the zipscript default refuses any upload before an .sfv ("533 You must upload sfv first"); lab files are arbitrary
[ -f config/plugins/zipscript.conf ] || sed 's/^sfvfirst.required=.*/sfvfirst.required=false/' config/plugins/zipscript.conf.dist > config/plugins/zipscript.conf
openssl pkcs12 -export -name drftpd -inkey /lab/certs/drftpd.key -in /lab/certs/drftpd.crt -certfile /lab/certs/ca.crt \
        -passout pass:drftpd -out config/drftpd.key
(
  # bootstrap over the control port from localhost (the default account drftpd/drftpd only accepts 127.0.0.1)
  i=0; until nc -z 127.0.0.1 2121 2>/dev/null; do i=$((i+1)); [ $i -gt 120 ] && exit 1; sleep 1; done
  sleep 2
  { printf 'USER drftpd\r\n'; sleep 1; printf 'PASS drftpd\r\n'; sleep 1
    printf 'SITE ADDSLAVE %s\r\n' "${DRFTPD_SLAVE:-slave1}"; sleep 1
    printf 'SITE SLAVE %s ADDMASK *@%s\r\n' "${DRFTPD_SLAVE:-slave1}" "${DRFTPD_NET_MASK:-10.213.77.*}"; sleep 1
    printf 'SITE ADDIP drftpd *@%s\r\n' "${DRFTPD_NET_MASK:-10.213.77.*}"; sleep 1
    printf 'QUIT\r\n'; sleep 1; } | nc 127.0.0.1 2121 > logs/bootstrap.log 2>&1 || true
  # Only now may anything else connect: see the healthcheck in compose.yml.
  touch logs/bootstrap.done
) &
exec java -classpath "lib/*:build/*" org.drftpd.master.Master
