# Docker commands for parchiste. Run `make` to list them.

IMAGE        ?= parchiste
DEV_IMAGE    ?= parchiste-dev
CARGO_VOLUME ?= parchis-cargo
ABIS         ?= x86_64 arm64-v8a

DEV_RUN = docker run --rm -v "$(CURDIR)":/app -v $(CARGO_VOLUME):/usr/local/cargo/registry

.DEFAULT_GOAL := help
.PHONY: help build dev-image test lint fmt fmt-check shell check android-test android-apk desktop-deb clean

help: ## List the commands
	@grep -E '^[a-zA-Z_-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "}; {printf "  make %-12s %s\n", $$1, $$2}'

## Build image

build: ## Build the library in Docker and run the tests
	docker build --target build -t $(IMAGE) .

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

shell: dev-image ## Open a shell in the development image
	$(DEV_RUN) -it $(DEV_IMAGE) bash

check: fmt-check lint test ## Formatting, Clippy and tests together

## Android image

android-test: ## Run the unit tests of the Android app
	docker build --target android-test .

android-apk: ## Build the debug APK into ./parchiste-debug.apk; ABIS="x86_64" for the emulator only
	docker build --target apk --build-arg ANDROID_ABIS="$(ABIS)" --output type=local,dest=. .

## Ubuntu desktop package

desktop-deb: ## Build the Ubuntu desktop app into ./parchiste_<version>_<arch>.deb
	docker build --target deb --output type=local,dest=. .

## Cleanup

clean: ## Remove the images, the downloaded-crates volume and the build caches
	-docker rmi $(IMAGE) $(DEV_IMAGE) $(IMAGE)-android
	-docker volume rm $(CARGO_VOLUME)
	-docker builder prune -f --filter type=exec.cachemount
	-rm -f parchiste-debug.apk parchiste_*.deb
