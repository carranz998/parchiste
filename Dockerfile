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

# Android NDK stage: cross-compile Rust for x86_64-linux-android (emulator) and aarch64-linux-android (real phones).
FROM build AS android-ndk
RUN apt-get update && apt-get install -y --no-install-recommends wget unzip && rm -rf /var/lib/apt/lists/*
ENV NDK_VERSION=r27c
ENV ANDROID_NDK_HOME=/opt/android-ndk
RUN wget -q "https://dl.google.com/android/repository/android-ndk-${NDK_VERSION}-linux.zip" -O /tmp/ndk.zip \
 && unzip -q /tmp/ndk.zip -d /opt \
 && mv /opt/android-ndk-${NDK_VERSION} ${ANDROID_NDK_HOME} \
 && rm /tmp/ndk.zip
RUN rustup target add x86_64-linux-android aarch64-linux-android
RUN mkdir -p /app/.cargo \
 && printf '[target.x86_64-linux-android]\nlinker = "%s/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android26-clang"\n\n[target.aarch64-linux-android]\nlinker = "%s/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"\n' \
    "${ANDROID_NDK_HOME}" "${ANDROID_NDK_HOME}" > /app/.cargo/config.toml
RUN cargo build --release --locked --target x86_64-linux-android --lib
RUN cargo build --release --locked --target aarch64-linux-android --lib

# Android FFI stage: generate Kotlin bindings for the Android library.
FROM android-ndk AS android-ffi
RUN cargo build --release --locked --features bindgen
RUN ./target/release/uniffi-bindgen generate \
    --library target/x86_64-linux-android/release/libparchiste.so \
    --language kotlin \
    --out-dir /app/bindings

# Android APK stage: build the debug APK with Gradle.
FROM gradle:8-jdk21 AS android-apk
USER root
RUN apt-get update && apt-get install -y --no-install-recommends wget unzip && rm -rf /var/lib/apt/lists/*
ENV ANDROID_HOME=/opt/android-sdk
ENV CMDLINE_TOOLS_VERSION=11076708
RUN mkdir -p ${ANDROID_HOME}/cmdline-tools \
 && wget -q "https://dl.google.com/android/repository/commandlinetools-linux-${CMDLINE_TOOLS_VERSION}_latest.zip" -O /tmp/cmdtools.zip \
 && unzip -q /tmp/cmdtools.zip -d ${ANDROID_HOME}/cmdline-tools \
 && mv ${ANDROID_HOME}/cmdline-tools/cmdline-tools ${ANDROID_HOME}/cmdline-tools/latest \
 && rm /tmp/cmdtools.zip
RUN yes | ${ANDROID_HOME}/cmdline-tools/latest/bin/sdkmanager --licenses > /dev/null 2>&1
RUN ${ANDROID_HOME}/cmdline-tools/latest/bin/sdkmanager \
    "platforms;android-35" "build-tools;35.0.0"
WORKDIR /app
COPY android/ ./
COPY --from=android-ffi /app/bindings/uniffi/parchiste/ app/src/main/java/uniffi/parchiste/
COPY --from=android-ndk /app/target/x86_64-linux-android/release/libparchiste.so app/src/main/jniLibs/x86_64/libparchiste.so
COPY --from=android-ndk /app/target/aarch64-linux-android/release/libparchiste.so app/src/main/jniLibs/arm64-v8a/libparchiste.so
COPY configs/board_parameters.json app/src/main/assets/board_parameters.json
RUN gradle assembleDebug --no-daemon
