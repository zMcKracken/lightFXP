#!/bin/sh
set -eu
useradd -u 1000 -m -d /srv/ftp -s /bin/bash tester 2>/dev/null || true
echo 'tester:tester' | chpasswd
mkdir -p /var/run/vsftpd/empty; chown tester /srv/ftp
install -m 600 /lab/certs/vsftpd.key /etc/vsftpd.key
install -o root -g root -m 600 /lab/conf/${VSFTPD_CONF:-vsftpd.conf} /etc/vsftpd.lab.conf
# second listener: implicit FTPS on 990 (vsftpd has one listener per process)
{ grep -v -E '^(listen_port|implicit_ssl|vsftpd_log_file)=' /etc/vsftpd.lab.conf; echo implicit_ssl=YES; echo listen_port=990; echo vsftpd_log_file=/var/log/vsftpd-implicit.log; } > /etc/vsftpd.implicit.conf
chmod 600 /etc/vsftpd.implicit.conf
vsftpd /etc/vsftpd.implicit.conf &
# third listener: 2121, with vsftpd's own default of refusing a data connection that does not
# resume the control connection's TLS session (the main listener has that off, for FXP)
{ grep -v -E '^(listen_port|require_ssl_reuse|vsftpd_log_file)=' /etc/vsftpd.lab.conf; echo require_ssl_reuse=YES; echo listen_port=2121; echo vsftpd_log_file=/var/log/vsftpd-strict.log; } > /etc/vsftpd.strict.conf
chmod 600 /etc/vsftpd.strict.conf
vsftpd /etc/vsftpd.strict.conf &
exec vsftpd /etc/vsftpd.lab.conf
