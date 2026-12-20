# Docker commands for parchiste. Run `make` to list them.
#
# Pass options to the program with ARGS, for example:
#   make run ARGS="--hallway-length 7"
#   make config CONFIG=my-board.json

IMAGE        ?= parchiste
DEV_IMAGE    ?= parchiste-dev
CARGO_VOLUME ?= parchis-cargo
ARGS         ?=
CONFIG       ?= configs/board_parameters.json
ABIS         ?= x86_64 arm64-v8a

DEV_RUN = docker run --rm -v "$(CURDIR)":/app -v $(CARGO_VOLUME):/usr/local/cargo/registry

.DEFAULT_GOAL := help
.PHONY: help build run config dev-image test lint fmt fmt-check dev-run shell check android-apk clean

help: ## List the commands
	@grep -E '^[a-zA-Z_-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "}; {printf "  make %-11s %s\n", $$1, $$2}'

## Program image

build: ## Build the program image (installs Rust, compiles, runs the tests)
	docker build -t $(IMAGE) .

run: build ## Build the board and print it as JSON; options go in ARGS
	docker run --rm -i $(IMAGE) - $(ARGS) < "$(CONFIG)"

config: build ## Build the board from your own file: CONFIG=path/to/board.json
	docker run --rm -i $(IMAGE) - $(ARGS) < "$(CONFIG)"

## Development image (mounts this folder)

dev-image: ## Build the development image (Rust, Cargo, Clippy, rustfmt)
	docker build --target dev -t $(DEV_IMAGE) .

test: dev-image ## Run the tests on your current code
	$(DEV_RUN) $(DEV_IMAGE) cargo test

lint: dev-image ## Run Clippy and fail on any warning
	$(DEV_RUN) $(DEV_IMAGE) cargo clippy --all-targets -- -D warnings

fmt: dev-image ## Format the code
	$(DEV_RUN) $(DEV_IMAGE) cargo fmt

fmt-check: dev-image ## Check the formatting without changing files
	$(DEV_RUN) $(DEV_IMAGE) cargo fmt --check

dev-run: dev-image ## Run your current code without rebuilding the program image; options go in ARGS
	$(DEV_RUN) $(DEV_IMAGE) cargo run --quiet -- $(ARGS)

shell: dev-image ## Open a shell in the development image
	$(DEV_RUN) -it $(DEV_IMAGE) bash

check: fmt-check lint test ## Formatting, Clippy and tests together

## Android image

android-apk: ## Build the debug APK into ./parchiste-debug.apk; ABIS="x86_64" for the emulator only
	docker build --target apk --build-arg ANDROID_ABIS="$(ABIS)" --output type=local,dest=. .

## Cleanup

clean: ## Remove the images, the downloaded-crates volume and the build caches
	-docker rmi $(IMAGE) $(DEV_IMAGE) $(IMAGE)-android
	-docker volume rm $(CARGO_VOLUME)
	-docker builder prune -f --filter type=exec.cachemount
	-rm -f parchiste-debug.apk
