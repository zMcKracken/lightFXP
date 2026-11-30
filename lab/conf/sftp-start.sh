#!/bin/sh
set -eu
useradd -u 1000 -M -d /upload -s /usr/sbin/nologin tester 2>/dev/null || true
echo 'tester:tester' | chpasswd
# chroot must be root-owned and not group/world writable; /upload inside it is the user's writable dir
mkdir -p /srv/sftp/upload /run/sshd /etc/ssh/lab; chown root:root /srv/sftp; chmod 755 /srv/sftp; chown tester:tester /srv/sftp/upload
install -m 600 /lab/certs/ssh/ssh_host_ed25519_key /lab/certs/ssh/ssh_host_rsa_key /etc/ssh/lab/
install -m 644 /lab/certs/ssh/client_ed25519.pub /etc/ssh/lab/authorized_keys_tester
# a user with a shell and a home of its own, for the second server
useradd -u 1001 -m -d /home/shell -s /bin/sh shell 2>/dev/null || true
echo 'shell:shell' | chpasswd
# in a container the audit login id cannot be set: with "required" every PAM login would fail
sed -i 's/^session\s\+required\s\+pam_loginuid.so/session optional pam_loginuid.so/' /etc/pam.d/sshd
/usr/sbin/sshd -e -f /lab/conf/sshd_config_kbd
exec /usr/sbin/sshd -D -e -f /lab/conf/sshd_config
