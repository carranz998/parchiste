# parchiste

Builds a Parchís board for N players from its structure parameters and checks
it against the design rules.

The only thing you need installed is Docker with the buildx plugin (BuildKit).
Docker Desktop includes it; on Linux install the `docker-buildx-plugin` package.
Run every command below from this folder.

## Quick start with make

The Makefile wraps every Docker command below. Run `make` to list them.

```
make build                                 # build the library in Docker and run the tests
make test                                  # tests on your current code
make check                                 # formatting, Clippy and tests
make shell                                 # a shell with Rust and Cargo
make android-apk                           # build the Android app into parchiste-debug.apk
make android-apk ABIS=x86_64               # faster: emulator only (or ABIS=arm64-v8a for phones)
make clean                                 # remove the images and the build caches
```

`make` comes with macOS and Linux. On Windows, use it from WSL or Git Bash, or
run the Docker commands below directly.

The Rust library owns the board parameters: their defaults
(`BoardConfig::default` in `src/config.rs`), the design rules every board must
follow (`Constraints::design_rules`) and the players and their colours. The
Android app gets the defaults from it, lets you edit them on its start screen
and sends them back as the same `BoardConfig` record, generated for Kotlin by
UniFFI; the library checks them, builds the board and returns it drawn as an
SVG document. The app shows that SVG as vector graphics: pinch to zoom,
drag to scroll, double-tap to zoom in on a spot or back out to the whole board.
A config the library rejects is shown as a list of reasons, not a crash.

The SVG grows with the number of rows and columns, not with the number of
squares, so long rows stay cheap. The library still refuses boards above
100 players, 10 000 track squares per row or 1 000 hallway squares.

## Build the Android app

```
make android-apk
```

This builds the Rust library for Android phones (arm64) and the emulator
(x86_64), generates its Kotlin bindings, and builds a debug APK with Gradle, all
in Docker. The APK is written to `parchiste-debug.apk` in this folder. The first
build downloads the Android NDK, SDK and Gradle dependencies, so it takes a
while; later builds reuse them and only recompile what changed. Building one ABI
(`ABIS=x86_64` for the emulator, `ABIS=arm64-v8a` for phones) is faster still.

Without make:

```
docker build --target apk --output type=local,dest=. .
docker build --target apk --build-arg ANDROID_ABIS=x86_64 --output type=local,dest=. .
```

The Android build does not run the Rust tests; use `make test` for that.

To install it on a connected phone or a running emulator, use `adb` from the
Android SDK platform-tools: `adb install -r parchiste-debug.apk`.

## Work on the code

The `dev` image has Rust, Cargo, Clippy and rustfmt. Mount this folder into it
and run Cargo there:

```
docker build --target dev -t parchiste-dev .
docker run --rm -it -v "$PWD":/app -v parchis-cargo:/usr/local/cargo/registry parchiste-dev cargo test
docker run --rm -it -v "$PWD":/app -v parchis-cargo:/usr/local/cargo/registry parchiste-dev
```

The last command opens a shell. The `parchis-cargo` volume keeps downloaded
crates between runs, and build output stays inside the container, out of this
folder. In Windows PowerShell, write `${PWD}` instead of `"$PWD"`.

`make build` (or `docker build --target build -t parchiste .`) compiles the
library and runs the tests in a fresh image.
