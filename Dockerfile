# syntax=docker/dockerfile:1
#
# Needs BuildKit (docker buildx). Cache mounts keep downloaded crates, Rust build
# output and Gradle dependencies between builds, so a rebuild after a code change
# only recompiles what changed. Independent stages run in parallel.

# Everything needed to build and test the project: Rust, Cargo, Clippy, rustfmt.
FROM rust:1-slim-trixie AS toolchain
RUN rustup component add clippy rustfmt
WORKDIR /app

# Compiles and tests the library. The build output lives in a cache mount.
FROM toolchain AS build
COPY Cargo.toml Cargo.lock uniffi-bindgen.rs ./
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=target-host,sharing=locked,target=/app/target \
    cargo test --release --locked

# Development shell: mount the project at /app and run cargo commands.
# Build output goes to /target so it doesn't land in your project folder.
FROM toolchain AS dev
ENV CARGO_TARGET_DIR=/target
CMD ["bash"]

# Android NDK and Rust Android targets. Does not depend on the source code, so
# editing the code never downloads the NDK again.
FROM toolchain AS android-ndk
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

# Cross-compiles the Rust library for the Android ABIs in ANDROID_ABIS:
# x86_64 (emulator) and/or arm64-v8a (real phones).
FROM android-ndk AS android-lib
ARG ANDROID_ABIS="x86_64 arm64-v8a"
COPY Cargo.toml Cargo.lock uniffi-bindgen.rs ./
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=target-android,sharing=locked,target=/app/target \
    set -e; targets=""; \
    for abi in ${ANDROID_ABIS}; do \
      case "$abi" in \
        x86_64) t=x86_64-linux-android ;; \
        arm64-v8a) t=aarch64-linux-android ;; \
        *) echo "Unknown ABI: $abi (use x86_64 or arm64-v8a)" >&2; exit 1 ;; \
      esac; \
      targets="$targets --target $t"; \
    done; \
    cargo build --release --locked --lib $targets; \
    for abi in ${ANDROID_ABIS}; do \
      case "$abi" in x86_64) t=x86_64-linux-android ;; arm64-v8a) t=aarch64-linux-android ;; esac; \
      mkdir -p /out/jniLibs/$abi; \
      cp target/$t/release/libparchiste.so /out/jniLibs/$abi/; \
    done

# Generates the Kotlin bindings. The bindings are the same for every platform,
# so they are read from the host library: no NDK needed, and this stage runs in
# parallel with the Android build.
FROM toolchain AS android-ffi
COPY Cargo.toml Cargo.lock uniffi-bindgen.rs ./
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=target-bindgen,sharing=locked,target=/app/target \
    cargo build --release --locked --features bindgen \
 && ./target/release/uniffi-bindgen generate \
    --library target/release/libparchiste.so \
    --language kotlin \
    --out-dir /app/bindings

# Android SDK. Does not depend on the Rust stages, so it runs in parallel.
FROM gradle:8-jdk21 AS android-sdk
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

# The Android project with its Kotlin bindings. Gradle's downloaded dependencies
# stay in a cache mount between builds.
FROM android-sdk AS android-app
ENV GRADLE_USER_HOME=/cache/gradle
WORKDIR /app
COPY android/ ./
COPY --from=android-ffi /app/bindings/uniffi/parchiste/ app/src/main/java/uniffi/parchiste/

# Runs the unit tests of the app. They need no phone and no Rust library.
FROM android-app AS android-test
RUN --mount=type=cache,id=gradle,target=/cache/gradle \
    gradle testDebugUnitTest --no-daemon --stacktrace

# Android APK stage: build the debug APK with Gradle.
FROM android-app AS android-apk
COPY --from=android-lib /out/jniLibs/ app/src/main/jniLibs/
RUN --mount=type=cache,id=gradle,target=/cache/gradle \
    gradle assembleDebug --no-daemon --stacktrace

# Just the APK, for `docker build --output` to write into a folder.
FROM scratch AS apk
COPY --from=android-apk /app/app/build/outputs/apk/debug/app-debug.apk /parchiste-debug.apk

# Ubuntu desktop app: the library built on the oldest supported Ubuntu LTS, so
# its glibc requirement is met on that release and every later one, plus its
# Python bindings and the GTK app, packaged as a .deb.
FROM ubuntu:22.04 AS desktop-toolchain
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl gcc libc6-dev \
 && rm -rf /var/lib/apt/lists/*
ENV CARGO_HOME=/usr/local/cargo RUSTUP_HOME=/usr/local/rustup PATH=/usr/local/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path
WORKDIR /app

FROM desktop-toolchain AS desktop-deb
COPY Cargo.toml Cargo.lock uniffi-bindgen.rs ./
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=target-desktop,sharing=locked,target=/app/target \
    cargo build --release --locked --features bindgen \
 && ./target/release/uniffi-bindgen generate \
    --library target/release/libparchiste.so \
    --language python \
    --out-dir /out/lib \
 && cp target/release/libparchiste.so /out/lib/
COPY desktop/ ./desktop/
RUN set -e; \
    version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); \
    arch=$(dpkg --print-architecture); \
    root=/pkg/parchiste; \
    install -d $root/DEBIAN $root/usr/bin $root/usr/lib/parchiste $root/usr/share/applications; \
    sed -e "s/@VERSION@/$version/" -e "s/@ARCH@/$arch/" desktop/control > $root/DEBIAN/control; \
    install -m 644 /out/lib/parchiste.py $root/usr/lib/parchiste/; \
    install -m 644 /out/lib/libparchiste.so $root/usr/lib/parchiste/; \
    install -m 755 desktop/parchiste_desktop.py $root/usr/lib/parchiste/; \
    install -m 644 -D -t $root/usr/lib/parchiste/parchiste_ui desktop/parchiste_ui/*.py; \
    install -m 755 desktop/parchiste $root/usr/bin/; \
    install -m 644 desktop/parchiste.desktop $root/usr/share/applications/; \
    strip --strip-unneeded $root/usr/lib/parchiste/libparchiste.so; \
    mkdir -p /out/deb; \
    dpkg-deb --root-owner-group --build $root /out/deb/parchiste_${version}_${arch}.deb

# Just the .deb, for `docker build --output` to write into a folder.
FROM scratch AS deb
COPY --from=desktop-deb /out/deb/ /
