# syntax=docker/dockerfile:1
FROM node:24-bookworm-slim AS frontend
WORKDIR /app/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web ./
COPY data/seat-sections.csv /app/data/
RUN npm run build

FROM rust:1.93-bookworm AS build
WORKDIR /app
ENV CARGO_BUILD_JOBS=2
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
COPY data ./data
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked && cp target/release/beanstalk-tickets /usr/local/bin/

FROM build AS test
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo test --release --locked

FROM debian:bookworm-slim
RUN groupadd --system tickets && useradd --system --gid tickets tickets
WORKDIR /app
COPY --from=build /usr/local/bin/beanstalk-tickets /usr/local/bin/
COPY --from=frontend /app/web/dist ./web/dist
USER tickets
EXPOSE 8080
ENTRYPOINT ["beanstalk-tickets"]
