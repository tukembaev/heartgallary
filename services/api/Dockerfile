FROM rust:1.100-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/heartgallery-api /usr/local/bin/heartgallery-api
ENV MIGRATIONS_DIR=/migrations \
    RUST_LOG=info
EXPOSE 8080
USER nobody
CMD ["heartgallery-api"]
