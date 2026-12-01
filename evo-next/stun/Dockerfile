FROM rust:1 AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN useradd --system --no-create-home --shell /usr/sbin/nologin stun
COPY --from=build /src/target/release/evo-stun /usr/local/bin/evo-stun
USER stun
EXPOSE 3478/udp 3479/udp
ENTRYPOINT ["/usr/local/bin/evo-stun"]
