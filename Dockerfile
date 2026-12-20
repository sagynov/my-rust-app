# Сборка фронтенда (Alpine.js + Vite) в frontend/dist
FROM node:24-slim AS frontend
WORKDIR /frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

FROM rust:1-trixie AS builder
WORKDIR /app
# только исходники Rust: правки фронтенда не сбрасывают кеш cargo
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked --bins

FROM debian:trixie-slim
COPY --from=builder /app/target/release/myapp \
                    /app/target/release/worker \
                    /app/target/release/cleanup \
                    /app/target/release/bot \
                    /usr/local/bin/
COPY --from=frontend /frontend/dist /app/static
USER nobody
ENV BIND_ADDR=0.0.0.0:3000 \
    STATIC_DIR=/app/static
EXPOSE 3000
# API по умолчанию; для фоновых процессов переопределите команду: `worker`, `cleanup` или `bot`
CMD ["myapp"]
