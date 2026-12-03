# rmx-server: build context is this directory (`docker build -f exchange/Dockerfile exchange`).
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release --locked -p rmx-server

# Small runtime: glibc + libgcc only (sqlx talks plain Postgres inside the Docker network; no TLS).
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/rmx-server /usr/local/bin/rmx-server
ENV RMX_PORT=7020 \
    RMX_BIND=0.0.0.0
EXPOSE 7020
USER nonroot
ENTRYPOINT ["/usr/local/bin/rmx-server"]
