# rmx-server: build context is this directory (`docker build -f exchange/Dockerfile exchange`).
#
# Dependencies build in their own stage (cargo-chef), keyed on the manifests and Cargo.lock only, so a source edit
# rebuilds the workspace crates and nothing else. CI keeps that stage in the registry cache `cache-deps`
# (docker-bake.hcl `cache-exchange`, published by build-cache.yml), because an inline cache holds only the final
# image's layers.
FROM rust:1-bookworm AS chef
RUN cargo install cargo-chef --locked --version ^0.1
WORKDIR /src

FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS deps
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json

FROM deps AS build
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release --locked -p rmx-server
# Mount point of the research-archive volume (compose `exchange-archive`); a new volume takes its nonroot ownership.
RUN mkdir -p /out/archive

# Small runtime: glibc + libgcc only (sqlx talks plain Postgres inside the Docker network; no TLS).
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/rmx-server /usr/local/bin/rmx-server
COPY --from=build --chown=65532:65532 /out/archive /var/lib/rmx/archive
ENV RMX_PORT=7020 \
    RMX_BIND=0.0.0.0
EXPOSE 7020
USER nonroot
ENTRYPOINT ["/usr/local/bin/rmx-server"]
