# Docker commands for parchiste. Run `make` to list them.
#
# Pass options to the program with ARGS, for example:
#   make run ARGS="--json"
#   make config CONFIG=my-board.json

IMAGE        ?= parchiste
DEV_IMAGE    ?= parchiste-dev
CARGO_VOLUME ?= parchis-cargo
ARGS         ?=
CONFIG       ?= configs/board_parameters.json

DEV_RUN = docker run --rm -v "$(CURDIR)":/app -v $(CARGO_VOLUME):/usr/local/cargo/registry

.DEFAULT_GOAL := help
.PHONY: help build run json config dev-image test lint fmt fmt-check dev-run shell check kotlin-build kotlin-run android-build android-apk clean

help: ## List the commands
	@grep -E '^[a-zA-Z_-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "}; {printf "  make %-11s %s\n", $$1, $$2}'

## Program image

build: ## Build the program image (installs Rust, compiles, runs the tests)
	docker build -t $(IMAGE) .

run: build ## Build the board and print a summary; options go in ARGS
	docker run --rm -i $(IMAGE) - $(ARGS) < "$(CONFIG)"

json: build ## Print the whole board as JSON; options go in ARGS
	docker run --rm -i $(IMAGE) --json - $(ARGS) < "$(CONFIG)"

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

## Kotlin image

kotlin-build: ## Build the Kotlin CLI image (Rust + UniFFI + Kotlin, all in Docker)
	docker build --target kotlin-rt -t $(IMAGE)-kotlin .

kotlin-run: kotlin-build ## Build the board from Kotlin; uses CONFIG
	docker run --rm -v "$(CURDIR)/$(CONFIG)":/config.json:ro $(IMAGE)-kotlin /config.json

## Android image

android-build: ## Build the Android APK image (Rust + NDK + Gradle, all in Docker)
	docker build --target android-apk -t $(IMAGE)-android .

android-apk: android-build ## Build and extract the debug APK to ./parchiste-debug.apk
	docker create --name parchiste-apk-tmp $(IMAGE)-android true
	docker cp parchiste-apk-tmp:/app/app/build/outputs/apk/debug/app-debug.apk ./parchiste-debug.apk
	docker rm parchiste-apk-tmp

## Cleanup

clean: ## Remove all images and the downloaded-crates volume
	-docker rmi $(IMAGE) $(DEV_IMAGE) $(IMAGE)-kotlin $(IMAGE)-android
	-docker volume rm $(CARGO_VOLUME)
	-rm -f parchiste-debug.apk
