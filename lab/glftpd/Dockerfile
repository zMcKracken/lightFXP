# glftpd, built locally from the official binary tarball (closed source; see LICENSE inside the tarball).
# Nothing is vendored: the tarball is fetched at build time and pinned by checksum.
FROM debian:13-slim
ARG DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends xinetd openssl procps \
 && rm -rf /var/lib/apt/lists/* /etc/xinetd.d/*
ARG GLFTPD_VERSION=2.17
ARG GLFTPD_URL=https://glftpd.io/files/glftpd-LNX-2.17_4.0.3_x64.tgz
ARG GLFTPD_SHA256=42c1f8ee605b7a8fc8352311616049a0d0349c64d7a2880fc13ce903d014056b
ARG GLFTPD_SHA512=34d3a83bcf2ef92ceab7be66d4286227b6e6c3df0c80ffee7a777c90063a2a4600ac60bf36644602eb3af80562a1eb583245d78f4741611d7e442a7d77e452bb
ADD --checksum=sha256:${GLFTPD_SHA256} ${GLFTPD_URL} /tmp/gl.tgz
RUN set -eux; echo "${GLFTPD_SHA512}  /tmp/gl.tgz" | sha512sum -c; \
    mkdir /glftpd; tar -xzf /tmp/gl.tgz --strip-components=1 -C /glftpd; rm /tmp/gl.tgz; \
    cd /glftpd; mkdir -p dev site ftp-data/msgs ftp-data/logs; chmod 777 site; \
    ./libcopy.sh /glftpd; chown -R 0:0 /glftpd
COPY xinetd.conf /etc/xinetd.conf
COPY entrypoint.sh /entrypoint.sh
EXPOSE 1337 990
ENTRYPOINT ["/entrypoint.sh"]
