#!/bin/sh
set -eu
cd /home/drftpd/slave
sed -e "s/^slave.name=.*/slave.name=${DRFTPD_SLAVE:-slave1}/" -e "s/^master.host=.*/master.host=${DRFTPD_MASTER:-10.213.77.31}/" \
    -e "s/^#slave.portfrom=.*/slave.portfrom=${DRFTPD_SLAVE_PORTFROM:-50650}/" -e "s/^#slave.portto=.*/slave.portto=${DRFTPD_SLAVE_PORTTO:-50699}/" \
    config/slave.conf.dist > config/slave.conf
openssl pkcs12 -export -name drftpd -inkey /lab/certs/drftpd.key -in /lab/certs/drftpd.crt -certfile /lab/certs/ca.crt \
        -passout pass:drftpd -out config/drftpd.key
# the master only accepts the slave after the bootstrap has registered it; the slave process exits when refused, so retry
while :; do java -classpath "lib/*:build/*" org.drftpd.slave.Slave || true; sleep 3; done
