# parchiste

Builds a Parchís board for N players from its structure parameters and checks
it against the design rules.

The only thing you need installed is Docker with the buildx plugin (BuildKit).
Docker Desktop includes it; on Linux install the `docker-buildx-plugin` package.
Run every command below from this folder.

## Quick start with make

The Makefile wraps every Docker command below. Run `make` to list them.

```
make config CONFIG=my-board.json           # your own config file
make run                                   # default board_parameters.json
make run ARGS="--hallway-length 7"
make test                                  # tests on your current code
make check                                 # formatting, Clippy and tests
make shell                                 # a shell with Rust and Cargo
make android-apk                           # build the Android app into parchiste-debug.apk
make android-apk ABIS=x86_64               # faster: emulator only (or ABIS=arm64-v8a for phones)
make clean                                 # remove the images and the build caches
```

`make` comes with macOS and Linux. On Windows, use it from WSL or Git Bash, or
run the Docker commands below directly.

## Run the program

Build the image once. This installs Rust, compiles the program and runs the
tests; the build fails if any test fails.

```
docker build -t parchiste .
```

Then run it. It prints the built board as JSON; the Android app draws it.
Anything after the image name is passed to the program:

```
docker run --rm -i parchiste - < my-board.json
docker run --rm parchiste --help                       # every option
```

To use your own config file, pipe it in with `-i` and `-`:

```
docker run --rm -i parchiste - < my-board.json
```

Exit codes: 0 the board was built, 1 the parameters break a rule (the program
lists which), 2 a bad option or config file.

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
docker run --rm -it -v "$PWD":/app -v parchis-cargo:/usr/local/cargo/registry parchiste-dev cargo run -- configs/board_parameters.json --hallway-length 7
docker run --rm -it -v "$PWD":/app -v parchis-cargo:/usr/local/cargo/registry parchiste-dev
```

The last command opens a shell. The `parchis-cargo` volume keeps downloaded
crates between runs, and build output stays inside the container, out of this
folder. In Windows PowerShell, write `${PWD}` instead of `"$PWD"`.

After editing the code, run `docker build -t parchiste .` again to update
the program image.
