# rmx-server: build context is this directory (`docker build -f exchange/Dockerfile exchange`).
#
# Dependencies build in their own stage (cargo-chef), keyed on the manifests and Cargo.lock only, so a source edit
# rebuilds the workspace crates and nothing else. CI keeps that stage in the registry cache `cache-deps`
# (docker-bake.hcl `cache-exchange`, published by build-cache.yml), because an inline cache holds only the final
# image's layers.
#
# The base images are pinned by tag and digest, and cargo-chef to one exact release (it runs beside the rmx-server
# source in the build): a re-pushed tag or a new 0.1.x never changes the build without a commit. Dependabot's docker
# entry proposes digest bumps as reviewed pull requests; bump cargo-chef here by hand (lib/__tests__/dockerfile-base-pins.test.ts).
FROM rust:1.100.1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS chef
RUN cargo install cargo-chef --locked --version =0.1.78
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
FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=build /src/target/release/rmx-server /usr/local/bin/rmx-server
COPY --from=build --chown=65532:65532 /out/archive /var/lib/rmx/archive
ENV RMX_PORT=7020 \
    RMX_BIND=0.0.0.0
EXPOSE 7020
USER nonroot
ENTRYPOINT ["/usr/local/bin/rmx-server"]
