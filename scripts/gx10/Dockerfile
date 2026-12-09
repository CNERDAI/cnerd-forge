FROM node:22.22.3-bookworm-slim@sha256:e21fc383b50d5347dc7a9f1cae45b8f4e2f0d39f7ade28e4eef7d2934522b752 AS node
FROM ubuntu:24.04@sha256:224a1869083a311ef3f13648a154ba79832fbef6364d31493642ca03082da254

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install --no-install-recommends --yes \
    build-essential ca-certificates curl file git pkg-config \
    libayatana-appindicator3-dev librsvg2-dev libssl-dev libwebkit2gtk-4.1-dev \
    dbus-x11 gnome-keyring libgtk-3-bin xauth xvfb \
    && rm -rf /var/lib/apt/lists/*

COPY --from=node /usr/local/ /usr/local/
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo
ENV PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup-init.sh \
    && sh /tmp/rustup-init.sh -y --profile minimal --default-toolchain 1.96.1 \
    && rm /tmp/rustup-init.sh \
    && npm install --global pnpm@11.11.0

ENV CARGO_BUILD_JOBS=4
WORKDIR /build
