# parchis-board

Builds a Parchís board for N players from its structure parameters and checks
it against the design rules.

The only thing you need installed is Docker. Run every command below from this
folder.

## Quick start with make

The Makefile wraps every Docker command below. Run `make` to list them.

```
make run                                   # default 4-player board
make run ARGS="--players 15"               # options for the program go in ARGS
make json ARGS="--players 6"               # the whole board as JSON
make safe-start                            # the 9-square-hallway preset
make config CONFIG=my-board.json           # your own config file
make test                                  # tests on your current code
make check                                 # formatting, Clippy and tests
make shell                                 # a shell with Rust and Cargo
make clean                                 # remove the images and the cache volume
```

`make` comes with macOS and Linux. On Windows, use it from WSL or Git Bash, or
run the Docker commands below directly.

## Run the program

Build the image once. This installs Rust, compiles the program and runs the
tests; the build fails if any test fails.

```
docker build -t parchis-board .
```

Then run it. Anything after the image name is passed to the program:

```
docker run --rm parchis-board                              # default 4-player board
docker run --rm parchis-board --safe-start                 # the safe-start preset
docker run --rm parchis-board --players 15                 # change parameters with options
docker run --rm parchis-board --players 6 --json           # the whole board as JSON
docker run --rm parchis-board --help                       # every option
```

To use your own config file, pipe it in with `-i` and `-`:

```
docker run --rm -i parchis-board - < my-board.json
```

Exit codes: 0 the board was built, 1 the parameters break a rule (the program
lists which), 2 a bad option or config file.

## Work on the code

The `dev` image has Rust, Cargo, Clippy and rustfmt. Mount this folder into it
and run Cargo there:

```
docker build --target dev -t parchis-board-dev .
docker run --rm -it -v "$PWD":/app -v parchis-cargo:/usr/local/cargo/registry parchis-board-dev cargo test
docker run --rm -it -v "$PWD":/app -v parchis-cargo:/usr/local/cargo/registry parchis-board-dev cargo run -- --players 8
docker run --rm -it -v "$PWD":/app -v parchis-cargo:/usr/local/cargo/registry parchis-board-dev
```

The last command opens a shell. The `parchis-cargo` volume keeps downloaded
crates between runs, and build output stays inside the container, out of this
folder. In Windows PowerShell, write `${PWD}` instead of `"$PWD"`.

After editing the code, run `docker build -t parchis-board .` again to update
the program image.
