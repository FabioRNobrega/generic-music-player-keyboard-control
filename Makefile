# Global Media Shortcuts — per-user install, no root required.
BIN       := global-media-shortcuts
PREFIX    ?= $(HOME)/.local
DEST      := $(PREFIX)/bin/$(BIN)
BUILD_TAG := localhost/global-media-shortcuts-build

.DEFAULT_GOAL := help
.PHONY: help install uninstall status build test clean check-platform

help: ## Show this help
	@echo "Global Media Shortcuts - global Ctrl+Alt media keys (Linux/KDE Plasma 6)"
	@echo
	@echo "Usage: make <target>"
	@echo
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "} {printf "  %-12s %s\n", $$1, $$2}'

check-platform:
	@if [ "$$(uname -s)" != "Linux" ]; then \
		echo "$$(uname -s) is not supported yet (Linux/KDE Plasma 6 only for now). No changes made."; exit 3; fi
	@case ":$${XDG_CURRENT_DESKTOP:-}:" in *:KDE:*) ;; *) \
		echo "Desktop '$${XDG_CURRENT_DESKTOP:-unknown}' is not supported yet (KDE Plasma 6 only for now). No changes made."; exit 3;; esac

build: ## Build dist/global-media-shortcuts in a pinned container
	@sh scripts/build.sh build

install: check-platform build ## Build, install to ~/.local/bin and register the shortcuts
	@install -Dm755 dist/$(BIN) $(DEST)
	@echo ">> Installed $(DEST)"
	@$(DEST) install

uninstall: check-platform ## Restore original shortcuts and remove the tool
	@if [ -x $(DEST) ]; then $(DEST) uninstall; else echo "$(DEST) not found; nothing to restore."; fi
	@rm -f $(DEST)
	@echo ">> Removed $(DEST)"
	@for e in podman docker; do \
		if command -v $$e >/dev/null 2>&1 && $$e image inspect $(BUILD_TAG) >/dev/null 2>&1; then \
			echo ">> Build image $(BUILD_TAG) is still present ($$e). Remove it with: make clean"; break; fi; done

status: ## Show whether the 5 shortcuts are active
	@$(DEST) status

test: ## Run unit tests in the pinned container
	@sh scripts/build.sh test

clean: ## Remove dist/, target/ and the build image
	@rm -rf ./dist ./target
	@for e in podman docker; do command -v $$e >/dev/null 2>&1 && $$e rmi -f $(BUILD_TAG) >/dev/null 2>&1 || true; done
	@echo ">> Removed dist/, target/ and the build image"
