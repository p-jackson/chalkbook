# syntax=docker/dockerfile:1
#
# Production image (ADR 0007): the `chalkbook` release binary and its asset
# bundle, run under Litestream by deploy/entrypoint.sh. Built by Fly's remote
# builder on every push to main (`flyctl deploy --remote-only`).

# The build and runtime stages use the same Debian release, so the binary
# links against the glibc it runs with. RUST_VERSION matches rust-toolchain.toml.
ARG RUST_VERSION=1.100.0
ARG DEBIAN_RELEASE=trixie

FROM rust:${RUST_VERSION}-${DEBIAN_RELEASE} AS chef
ARG RUST_VERSION
# The image's toolchain, so rustup doesn't fetch rust-toolchain.toml's
# rust-analyzer and friends for a build that doesn't need them.
ENV RUSTUP_TOOLCHAIN=${RUST_VERSION}
RUN cargo install --locked cargo-chef@0.1.78
WORKDIR /src

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
# Queries are checked against the committed .sqlx/ metadata, not a database.
ENV SQLX_OFFLINE=true
COPY --from=planner /src/recipe.json recipe.json
# Dependencies only: this layer is cached until Cargo.lock or a manifest changes.
RUN cargo chef cook --release --locked --recipe-path recipe.json
COPY . .
# The production build: `web` without test-support. Then its assets, bundled
# into target/release/assets/ next to the binary, where it loads them from.
RUN cargo build --release --locked -p web --bin chalkbook \
  && cargo run --release --locked -p xtask -- bundle target/release/chalkbook

FROM debian:${DEBIAN_RELEASE}-slim AS litestream
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates curl \
  && rm -rf /var/lib/apt/lists/*
COPY deploy/install-litestream.sh /tmp/
RUN /tmp/install-litestream.sh /usr/local/bin

FROM debian:${DEBIAN_RELEASE}-slim
# sqlite3 is for poking at the database over `fly ssh console`.
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates sqlite3 \
  && rm -rf /var/lib/apt/lists/*
COPY --from=litestream /usr/local/bin/litestream /usr/local/bin/litestream
COPY deploy/litestream.yml /etc/litestream.yml
COPY deploy/entrypoint.sh /app/entrypoint.sh
COPY --from=builder /src/target/release/chalkbook /app/chalkbook
COPY --from=builder /src/target/release/assets /app/assets
# So `fly ssh console -C "chalkbook …"` finds it.
ENV PATH=/app:$PATH
ENTRYPOINT ["/app/entrypoint.sh"]
