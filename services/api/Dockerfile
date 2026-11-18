FROM rust:1.100-bookworm AS build
WORKDIR /src
COPY crates/heart-domain crates/heart-domain
COPY services/api/Cargo.toml services/api/Cargo.lock services/api/
COPY services/api/src services/api/src
WORKDIR /src/services/api
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/services/api/target/release/heartgallery-api /usr/local/bin/heartgallery-api
ENV MIGRATIONS_DIR=/migrations \
    RUST_LOG=info
EXPOSE 8080
USER nobody
CMD ["heartgallery-api"]
