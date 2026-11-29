#!/bin/sh
# Regenerates the lab's throwaway test CA, server certificates and SSH keys in ./certs. TEST MATERIAL ONLY.
# usage: ./gen-certs.sh [--force]     (without --force existing files are kept)
set -eu
cd "$(dirname "$0")"; mkdir -p certs/ssh; cd certs
[ "${1:-}" = "--force" ] && rm -f ./*.crt ./*.key ./*.pem ./*.srl ssh/*
[ -f ca.crt ] || openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.crt -days 3650 -subj "/CN=LightFXP Lab Test CA" 2>/dev/null
issue() { # name ip [digest]
  n=$1; ip=$2; md=${3:-sha256}; [ -f "$n.pem" ] && return 0
  openssl req -newkey rsa:2048 -nodes -keyout "$n.key" -out "$n.csr" -subj "/CN=$n.lab.test" 2>/dev/null
  printf 'subjectAltName=DNS:%s,DNS:%s.lab.test,DNS:localhost,IP:%s,IP:127.0.0.1\nextendedKeyUsage=serverAuth,clientAuth\n' "$n" "$n" "$ip" > "$n.ext"
  openssl x509 -req "-$md" -in "$n.csr" -CA ca.crt -CAkey ca.key -CAcreateserial -out "$n.crt" -days 825 -extfile "$n.ext" 2>/dev/null
  cat "$n.key" "$n.crt" ca.crt > "$n.pem"; rm -f "$n.csr" "$n.ext"
}
issue gl1 10.213.77.11; issue gl2 10.213.77.12; issue proftpd 10.213.77.21; issue pureftpd 10.213.77.22
issue vsftpd 10.213.77.23; issue drftpd 10.213.77.31
issue legacy 10.213.77.51 sha1        # SHA-1 signature on purpose (legacy server)
[ -f ssh/ssh_host_ed25519_key ] || ssh-keygen -q -t ed25519 -N '' -C lab-sftp-host -f ssh/ssh_host_ed25519_key
[ -f ssh/ssh_host_rsa_key ]     || ssh-keygen -q -t rsa -b 3072 -N '' -C lab-sftp-host -f ssh/ssh_host_rsa_key
[ -f ssh/client_ed25519 ]       || ssh-keygen -q -t ed25519 -N '' -C lab-test-client -f ssh/client_ed25519
rm -f ca.srl; chmod 644 ./*.crt ./*.key ./*.pem ssh/*
echo "certs ready in $(pwd)"
