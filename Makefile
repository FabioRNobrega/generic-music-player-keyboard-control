# Global Media Shortcuts — per-user install, no root required.
BIN       := global-media-shortcuts
PREFIX    ?= $(HOME)/.local
DEST      := $(PREFIX)/bin/$(BIN)
BUILD_TAG := localhost/global-media-shortcuts-build
OS        := $(shell uname -s)
# macOS only: the background-only app bundle that runs the agent.
APP_NAME  := Global Media Shortcuts.app
APP_DIR   := $(HOME)/Applications
APP_EXE   := $(APP_DIR)/$(APP_NAME)/Contents/MacOS/$(BIN)
BUNDLE_ID := io.github.fabiornobrega.global-media-shortcuts

.DEFAULT_GOAL := help
.PHONY: help install uninstall status build test clean check-platform

help: ## Show this help
	@echo "Global Media Shortcuts - global media keys: Ctrl+Alt (Linux/KDE Plasma 6) or Cmd+Option (macOS 13+)"
	@echo
	@echo "Usage: make <target>"
	@echo
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "} {printf "  %-12s %s\n", $$1, $$2}'

check-platform:
ifeq ($(OS),Darwin)
	@true # the macOS version is checked by the binary itself
else
	@if [ "$(OS)" != "Linux" ]; then \
		echo "$(OS) is not supported yet (Linux/KDE Plasma 6 and macOS 13+ only for now). No changes made."; exit 3; fi
	@case ":$${XDG_CURRENT_DESKTOP:-}:" in *:KDE:*) ;; *) \
		echo "Desktop '$${XDG_CURRENT_DESKTOP:-unknown}' is not supported yet (KDE Plasma 6 only for now). No changes made."; exit 3;; esac
endif

build: ## Build the tool into dist/ in a pinned container
	@sh scripts/build.sh build

install: check-platform build ## Build, install for this user and register the shortcuts
ifeq ($(OS),Darwin)
	@mkdir -p "$(APP_DIR)" "$(dir $(DEST))"
	@if [ -f "$(APP_EXE)" ] && cmp -s "$(APP_EXE)" "dist/$(APP_NAME)/Contents/MacOS/$(BIN)"; then \
		echo ">> $(APP_DIR)/$(APP_NAME) is up to date (Accessibility permission kept)"; \
	else \
		if [ -f "$(APP_EXE)" ]; then \
			echo ">> The app changed since the last install. macOS ties the Accessibility permission to the exact app,"; \
			echo ">> so it will ask once more. Clearing the old entry (tccutil reset Accessibility $(BUNDLE_ID))."; \
			tccutil reset Accessibility $(BUNDLE_ID) >/dev/null 2>&1 || echo ">> (could not clear it; remove the old entry in System Settings if it stays off)"; \
		fi; \
		rm -rf "$(APP_DIR)/$(APP_NAME)"; \
		ditto "dist/$(APP_NAME)" "$(APP_DIR)/$(APP_NAME)"; \
		echo ">> Installed $(APP_DIR)/$(APP_NAME)"; \
	fi
	@ln -sfn "$(APP_EXE)" "$(DEST)"
	@echo ">> Linked $(DEST)"
else
	@mkdir -p "$(dir $(DEST))"
	@install -m755 dist/$(BIN) $(DEST)
	@echo ">> Installed $(DEST)"
endif
	@$(DEST) install

uninstall: check-platform ## Restore original shortcuts and remove the tool
	@if [ -x $(DEST) ]; then $(DEST) uninstall; else echo "$(DEST) not found; nothing to restore."; fi
	@rm -f $(DEST)
	@echo ">> Removed $(DEST)"
ifeq ($(OS),Darwin)
	@rm -rf "$(APP_DIR)/$(APP_NAME)"
	@echo ">> Removed $(APP_DIR)/$(APP_NAME)"
endif
	@for e in podman docker; do \
		if command -v $$e >/dev/null 2>&1 && { $$e image inspect $(BUILD_TAG) >/dev/null 2>&1 || $$e image inspect $(BUILD_TAG)-macos >/dev/null 2>&1; }; then \
			echo ">> A build image is still present ($$e). Remove it with: make clean"; break; fi; done

status: ## Show whether the 5 shortcuts are active
	@$(DEST) status

test: ## Run unit tests in the pinned container
	@sh scripts/build.sh test

clean: ## Remove dist/, target/ and the build images
	@rm -rf ./dist ./target
	@for e in podman docker; do command -v $$e >/dev/null 2>&1 && $$e rmi -f $(BUILD_TAG) $(BUILD_TAG)-macos >/dev/null 2>&1 || true; done
	@echo ">> Removed dist/, target/ and the build images"
