.PHONY: build run test deb clean fmt lint

build:
	cargo build --release

run:
	cargo build --bin snapshot-manager-helper
	cargo run --bin snapshot-manager

test:
	cargo test

fmt:
	cargo fmt --all

lint:
	cargo clippy --all-targets -- -D warnings

deb:
	@command -v cargo-deb >/dev/null 2>&1 || cargo install cargo-deb --locked
	cargo deb
	@ls -1 target/debian/*.deb

clean:
	cargo clean
