FROM debian:13-slim
ARG DEBIAN_FRONTEND=noninteractive
ARG PKGS
RUN apt-get update && apt-get install -y --no-install-recommends ${PKGS} openssl procps \
 && rm -rf /var/lib/apt/lists/*
