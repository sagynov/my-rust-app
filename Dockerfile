FROM rust:1-trixie AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --locked --bins

FROM debian:trixie-slim
COPY --from=builder /app/target/release/myapp \
                    /app/target/release/worker \
                    /app/target/release/cleanup \
                    /app/target/release/bot \
                    /usr/local/bin/
USER nobody
ENV BIND_ADDR=0.0.0.0:3000
EXPOSE 3000
# API по умолчанию; для фоновых процессов переопределите команду: `worker`, `cleanup` или `bot`
CMD ["myapp"]
