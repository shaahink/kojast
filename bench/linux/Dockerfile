# Linux bench images for trying existing file-search tools against the corpus volume.
#   docker build --target base  -t ifs-bench:base  .
#   docker build --target tools -t ifs-bench:tools .
FROM ubuntu:24.04 AS base
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      python3 plocate fd-find findutils time procps curl ca-certificates git xz-utils \
      strace inotify-tools sudo \
    && ln -s /usr/bin/fdfind /usr/local/bin/fd \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /work

# Build dependencies for FSearch (C/GTK3), EverythingX (Go) and Rust tools.
# Sources are built at run time into the ifs-build volume, because FSearch's
# Meson configure probes fanotify and needs the run-time privileges.
FROM base AS tools
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential meson ninja-build pkgconf appstream itstool libtool gettext \
      libglib2.0-dev libgtk-3-dev libicu-dev libpcre2-dev libxml2-utils \
      xvfb xdotool dbus-x11 golang-go sqlite3 \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
