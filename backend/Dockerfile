# Mains API: build once, run a small image.
#   docker build -t mains-api backend/
#   docker run --env-file backend/.env -p 8080:8080 mains-api

FROM rust:1-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates ffmpeg && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home /app mains
WORKDIR /app
COPY --from=build /app/target/release/mains-api /usr/local/bin/mains-api
RUN mkdir -p /app/uploads && chown mains /app/uploads
USER mains
ENV BIND_ADDR=0.0.0.0:8080 UPLOAD_DIR=/app/uploads
EXPOSE 8080
CMD ["mains-api"]
