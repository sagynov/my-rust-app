FROM rust:1-trixie AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --locked

FROM debian:trixie-slim
COPY --from=builder /app/target/release/myapp /usr/local/bin/myapp
USER nobody
ENV BIND_ADDR=0.0.0.0:3000
EXPOSE 3000
CMD ["myapp"]