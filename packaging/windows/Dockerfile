# SPDX-License-Identifier: GPL-3.0-or-later
#
# Everything needed to build LightFXP for 64-bit Windows from Linux and to
# wrap it in an installer: the MinGW-w64 compiler, NSIS, and what the C
# code among the dependencies wants (NASM and CMake for the TLS library,
# Perl and make for OpenSSL, built in for sites marked as legacy).
#
# Built and run by `cargo xtask package windows`; nothing here is LightFXP.
FROM debian:13-slim
ARG DEBIAN_FRONTEND=noninteractive
ARG RUST_VERSION
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates curl gcc libc6-dev \
        gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 binutils-mingw-w64-x86-64 \
        nsis nasm cmake make perl icoutils \
 && rm -rf /var/lib/apt/lists/*
# One toolchain for every user id: the build runs as whoever owns the sources.
# The components are the ones rust-toolchain.toml names, so that rustup finds
# everything in place and downloads nothing when the build starts.
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --profile minimal --default-toolchain "${RUST_VERSION}" \
          --target x86_64-pc-windows-gnu --component rustfmt,clippy \
 && chmod -R a+rwX /opt/rustup && chmod -R a+rX /opt/cargo
ENV CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc \
    CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++ \
    AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
WORKDIR /src
