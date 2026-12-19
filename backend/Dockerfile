FROM rust:1-slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY prompts ./prompts
COPY openapi.json ./
COPY migrations ./migrations
RUN cargo build --locked --release

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl sqlite3 \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /app/target/release/taza-aua-backend /app/taza-aua-backend
ENV BIND_ADDRESS=0.0.0.0:8081 DATABASE_URL=sqlite:///app/data/taza-aua.sqlite?mode=rwc
RUN mkdir -p /app/data
EXPOSE 8081
HEALTHCHECK --interval=15s --timeout=3s --retries=10 CMD curl -fs http://localhost:8081/api/health || exit 1
CMD ["/app/taza-aua-backend"]
