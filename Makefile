.PHONY: test fmt fmt-check lint check quality coverage audit clean help

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-20s\033[0m %s\n", $$1, $$2}'

test: ## Run the tests
	cargo test --all-features

fmt: ## Format the code
	cargo fmt --all

fmt-check: ## Check formatting
	cargo fmt --all -- --check

lint: ## Run clippy
	cargo clippy --all-targets --all-features -- -D warnings

check: fmt-check lint test ## Format, clippy, and tests

quality: check ## Same gate as check

coverage: ## Write an HTML coverage report
	cargo tarpaulin --all-features --out html --output-dir coverage/
	@echo "Coverage report: coverage/tarpaulin-report.html"

audit: ## Audit dependencies
	cargo audit

clean: ## Remove build and coverage output
	cargo clean
	rm -rf coverage/
