# Build context: evo-next/

# Stage 1: SPA bundle
FROM node:22-slim AS frontend
WORKDIR /frontend
COPY frontend/package*.json ./
RUN npm ci --ignore-scripts
COPY frontend/ ./
RUN npm run build

# Stage 2: backend binary (dependencies cached in their own layer)
FROM rust:1 AS backend
WORKDIR /build
COPY backend/Cargo.toml backend/Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs \
    && cargo build --release && rm -rf src
COPY backend/src ./src
COPY backend/migrations ./migrations
# Touch so cargo rebuilds the real sources over the cached dummy build.
RUN touch src/main.rs src/lib.rs && cargo build --release

# Stage 3: runtime
FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --no-create-home evo
WORKDIR /app
COPY --from=backend /build/target/release/evo-next /app/evo-next
COPY --from=frontend /frontend/dist /app/static
ENV STATIC_DIR=/app/static
USER evo
EXPOSE 8090
CMD ["/app/evo-next"]
