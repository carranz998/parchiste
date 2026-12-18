# Everything needed to build and test the project: Rust, Cargo, Clippy, rustfmt.
FROM rust:1-slim-trixie AS toolchain
RUN rustup component add clippy rustfmt
WORKDIR /app

# Builds the program. Dependencies are compiled in their own layer, so editing
# the source does not download or rebuild them again.
FROM toolchain AS build
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
 && echo 'fn main() {}' > src/main.rs \
 && touch src/lib.rs \
 && cargo build --release --locked \
 && rm -rf src
COPY src ./src
COPY configs ./configs
RUN touch src/lib.rs src/main.rs \
 && cargo test --release --locked \
 && cargo build --release --locked

# Development shell: mount the project at /app and run cargo commands.
# Build output goes to /target so it doesn't land in your project folder.
FROM toolchain AS dev
ENV CARGO_TARGET_DIR=/target
CMD ["bash"]

# Default image: just the program and the sample configs.
FROM debian:trixie-slim AS runtime
WORKDIR /app
COPY --from=build /app/target/release/parchis-board /usr/local/bin/parchis-board
COPY configs ./configs
USER nobody
ENTRYPOINT ["parchis-board"]
