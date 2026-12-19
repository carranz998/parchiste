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
COPY uniffi-bindgen.rs ./
RUN touch src/lib.rs src/main.rs \
 && cargo test --release --locked \
 && cargo build --release --locked

# Development shell: mount the project at /app and run cargo commands.
# Build output goes to /target so it doesn't land in your project folder.
FROM toolchain AS dev
ENV CARGO_TARGET_DIR=/target
CMD ["bash"]

# Runtime image: just the program.
FROM debian:trixie-slim AS runtime
WORKDIR /app
COPY --from=build /app/target/release/parchiste /usr/local/bin/parchiste
USER nobody
ENTRYPOINT ["parchiste"]

# FFI stage: build uniffi-bindgen and generate Kotlin bindings.
FROM build AS ffi
RUN cargo build --release --locked --features bindgen
RUN ./target/release/uniffi-bindgen generate \
    --library target/release/libparchiste.so \
    --language kotlin \
    --out-dir /app/bindings

# Kotlin stage: compile the Kotlin application.
FROM gradle:8-jdk21 AS kotlin
WORKDIR /app
COPY kotlin/ ./
COPY --from=ffi /app/bindings/uniffi/parchiste/ src/main/kotlin/uniffi/parchiste/
COPY --from=ffi /app/target/release/libparchiste.so /usr/lib/
RUN gradle installDist --no-daemon

# Kotlin runtime: just the Kotlin app + native library.
FROM eclipse-temurin:21-jre AS kotlin-rt
COPY --from=kotlin /app/build/install/parchiste-cli/ /opt/parchiste-cli/
COPY --from=ffi /app/target/release/libparchiste.so /usr/lib/
USER nobody
ENTRYPOINT ["/opt/parchiste-cli/bin/parchiste-cli"]
