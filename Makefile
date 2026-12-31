# GNU make (`make` or `mingw32-make`). Each recipe is a plain command, so any shell runs it.

PWSH := powershell -NoProfile -ExecutionPolicy Bypass -File
# Windows PowerShell can't load the modules a PowerShell 7 parent puts here; unset, it finds its own.
unexport PSModulePath
AUTOSTART ?=

.DEFAULT_GOAL := help
.PHONY: help build run test lint check installer install uninstall clean

help:
	@echo "make build       compila target/release/retro-stripe.exe"
	@echo "make run         ejecuta con una configuracion de desarrollo (target/dev-config.json)"
	@echo "make test        pruebas"
	@echo "make lint        clippy, los avisos son errores"
	@echo "make check       lint y test"
	@echo "make installer   crea el MSI y el ZIP portable en dist/"
	@echo "make install     crea e instala el MSI; con AUTOSTART=1 arranca con Windows"
	@echo "make uninstall   desinstala"
	@echo "make clean       borra lo compilado (target/); conserva dist/"

build:
	cargo build --release

run: export RETRO_STRIPE_CONFIG := target/dev-config.json
run:
	cargo run

test:
	cargo test

lint:
	cargo clippy --all-targets -- -D warnings

check: lint test

installer:
	$(PWSH) packaging/windows/package.ps1

install: installer
	$(PWSH) packaging/windows/install.ps1 -Autostart "$(AUTOSTART)"

uninstall:
	$(PWSH) packaging/windows/install.ps1 -Uninstall

clean:
	cargo clean
