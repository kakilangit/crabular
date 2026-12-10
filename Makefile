RUST_VERSION := $(shell grep 'rust-version = ' Cargo.toml | head -1 | sed 's/.*rust-version = "\(.*\)"/\1/')

# rustfmt.toml uses unstable options and needs nightly, pinned by date here, in
# rustfmt.toml and in the CI workflow. Bump all three together.
RUSTFMT_TOOLCHAIN := nightly-2026-12-04

.DEFAULT_GOAL := help

.PHONY: help
help: ## Show available targets
	@grep -hE '^[a-z-]+:.*## ' $(MAKEFILE_LIST) \
		| awk 'BEGIN {FS = ":"}; {desc = $$0; sub(/^.*## /, "", desc); printf "  %-14s %s\n", $$1, desc}'

.PHONY: install-rust
install-rust: ## Install Rust toolchain with required components
	rustup toolchain install $(RUST_VERSION)
	rustup component add rustfmt clippy --toolchain $(RUST_VERSION)
	rustup toolchain install $(RUSTFMT_TOOLCHAIN) --profile minimal --component rustfmt

.PHONY: check
check: ## Run cargo check
	cargo +$(RUST_VERSION) check --workspace --all-features

.PHONY: fmt
fmt: ## Format all code (pinned nightly)
	cargo +$(RUSTFMT_TOOLCHAIN) fmt

.PHONY: fmt-check
fmt-check: ## Check code formatting
	cargo +$(RUSTFMT_TOOLCHAIN) fmt --check

.PHONY: clippy
clippy: ## Run clippy lints
	cargo +$(RUST_VERSION) clippy --workspace --all-targets --all-features -- -D warnings -W clippy::pedantic

.PHONY: test
test: ## Run all tests
	cargo +$(RUST_VERSION) test --workspace --all-features

.PHONY: test-doc
test-doc: ## Run documentation tests
	cargo +$(RUST_VERSION) test --workspace --doc --all-features

.PHONY: examples
examples: ## Run examples
	cargo +$(RUST_VERSION) run --example table
	@echo "Running crabular-cli with CSV..."
	cargo +$(RUST_VERSION) run -p crabular-cli --release -- -i examples/data.csv
	@echo "Running crabular-cli with TSV..."
	cargo +$(RUST_VERSION) run -p crabular-cli --release -- -i examples/data.tsv --format tsv
	@echo "Running crabular-cli with JSON..."
	cargo +$(RUST_VERSION) run -p crabular-cli --release -- -i examples/data.json --format json
	@echo "Running crabular-cli with JSONL..."
	cargo +$(RUST_VERSION) run -p crabular-cli --release -- -i examples/data.jsonl --format jsonl

.PHONY: audit
audit: ## Run supply-chain checks: cargo-deny and a secret-pattern scan
	cargo deny check advisories bans licenses sources
	@out=$$(git grep -nIE '(AKIA[0-9A-Z]{16}|BEGIN (RSA|EC|OPENSSH) PRIVATE KEY|ghp_[A-Za-z0-9]{36}|xox[baprs]-)' -- . ':!Cargo.lock'); \
		status=$$?; \
		if [ $$status -eq 0 ]; then \
			echo "SECRET-LIKE PATTERN FOUND:"; echo "$$out"; exit 1; \
		elif [ $$status -eq 1 ]; then \
			echo "secret scan: clean"; \
		else \
			echo "secret scan: git grep failed (exit $$status)"; exit 1; \
		fi

.PHONY: ci
ci: fmt-check clippy audit test test-doc examples ## Run all CI checks

.PHONY: clean
clean: ## Clean build artifacts
	cargo +$(RUST_VERSION) clean
