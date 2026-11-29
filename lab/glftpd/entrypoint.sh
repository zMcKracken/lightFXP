#!/bin/sh
set -eu
cd /glftpd
mk() { [ -e "dev/$1" ] || mknod -m 666 "dev/$1" c 1 "$2"; }
mk null 3; mk zero 5; mk full 7; mk urandom 9
# config: the glftpd.conf shipped in the tarball with two lab changes, then the per-instance lines
# (GL_EXTRA_CONF is appended). Nothing from the glftpd distribution is kept in the repository.
sed -e 's|^CERT_FILE .*|CERT_FILE /glftpd/ftpd.pem|' -e 's|^max_users .*|max_users 100 20|' \
    /glftpd/glftpd.conf > /etc/glftpd.conf
grep -q '^CERT_FILE /glftpd/ftpd.pem$' /etc/glftpd.conf || { echo 'glftpd.conf: CERT_FILE line not found' >&2; exit 1; }
[ -n "${GL_PASV_ADDR:-}" ] && echo "pasv_addr ${GL_PASV_ADDR}" >> /etc/glftpd.conf
[ -n "${GL_PASV_PORTS:-}" ] && echo "pasv_ports ${GL_PASV_PORTS}" >> /etc/glftpd.conf
[ -n "${GL_EXTRA_CONF:-}" ] && printf '%b\n' "${GL_EXTRA_CONF}" >> /etc/glftpd.conf
sed 's/^#\?TLS_FTPS.*/TLS_FTPS 1/' /etc/glftpd.conf > /etc/glftpd-implicit.conf
install -m 600 "/lab/certs/${GL_CERT:-gl1}.pem" /glftpd/ftpd.pem
# users: passwd line = user:$salt$pbkdf2-sha1(100 iter):uid:gid:date:home:shell
adduser_gl() { # name hash flags
  echo "$1:$2:$3:100:0:/site:/bin/false" >> etc/passwd
  { echo "USER $1"; grep -v '^#' ftp-data/users/default.user | sed "s/^FLAGS .*/FLAGS $4/;s/^GROUP .*/GROUP NoGroup/;s/^RATIO .*/RATIO 0/;s/^LOGINS .*/LOGINS 50 0 -1 -1/";
    echo "IP *@*"; } > "ftp-data/users/$1"
}
if ! grep -q '^tester:' etc/passwd; then
  # password "tester": PBKDF2-HMAC-SHA1, salt 0a0b0c0d, 100 iterations
  adduser_gl tester "${GL_TESTER_HASH}" 101 "${GL_TESTER_FLAGS:-3}"
  echo "IP *@*" >> ftp-data/users/glftpd
fi
sed -i "s/GLIDENT/${GL_IDENT_ARGS:--I 0}/" /etc/xinetd.conf
exec xinetd -dontfork
