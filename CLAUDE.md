# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Retro-Stripe is a Windows launcher: a Mac OS 9 style Control Strip stuck to a screen edge, holding programs and
groups; groups open as Windows 3.11 Program Manager windows (the default theme; others can be chosen). UI text is
Spanish and English; code and comments are English.

## Commands

```sh
cargo build --release          # target/release/retro-stripe.exe (MSVC toolchain only, see build.rs)
cargo test                     # all tests
cargo test reorder_within      # one test, by name substring
cargo clippy --all-targets
make installer                 # MSI and portable zip in dist/ (needs WiX); `make` lists all targets
```

Only one instance runs at a time, on `%APPDATA%\retro-stripe\config.json`. Set `RETRO_STRIPE_CONFIG=<path>` to use another
file; that also skips the single-instance check, so use it for development. A running exe blocks relinking.
Panics are written to `panic.log` beside the config, since there is no console.

The installer (`packaging/windows`) is a per-user MSI; the version comes from `Cargo.toml`. Never change the
GUIDs in `retro-stripe.wxs`: upgrades depend on them. Version 0.1.0 was called Toobar;
the installer and `main.rs` take over its files. GitHub Actions (`windows.yml`) builds it on every
push and test-installs it; pushing a tag `vX.Y.Z` equal to the `Cargo.toml` version publishes a release. `assets/retro-stripe.ico` is drawn by `icon.ps1`.

## Architecture

Raw Win32 through `windows-sys`, painted with GDI; there is no GUI framework.

- `model.rs` (config, entries, moves) and `layout.rs` (rectangles, hit tests, drop positions) are pure and hold
  all the tests. Put new logic there when possible.
- `app.rs` owns the state and the actions shared by both window types, including drag and drop between them.
- `strip.rs` and `group.rs` are the two window procedures and their painting. `props.rs` is the edit dialog and
  `options.rs` the options one (theme, icon size), both built with the helpers in `dialog.rs`.
- Visual themes (`model::Theme`): `theme.rs` has the colours and fonts, `skin.rs` draws the parts, and
  `layout::Chrome` has the frame measures. A new theme needs all three plus `Theme::ALL` and `label`.
  Dark mode is derived: in `skin.rs` pass fixed surface colours through `Palette::tone`, and use `ink`/`text` for
  symbols and text.
- `lang.rs` picks the UI language. Write every UI text with both versions: `tr("es", "en")`, or `tf!` to format.
- `startup.rs` is the "start with Windows" registry entry (HKCU `Run`), shared with the installer; also reachable
  as `retro-stripe.exe --register-startup` / `--unregister-startup`.
- `win.rs` wraps shell calls, icons, file pickers and menus. `draw.rs` is the double-buffered canvas.

Rules that are easy to break:

- **Re-entrancy.** State is a thread-local `RefCell`, reached with `app::with`. Calls such as `SetWindowPos`,
  `DestroyWindow`, `ReleaseCapture`, menus, dialogs, `ShellExecuteW` and icon loading re-enter our window
  procedures. Never make them inside `with`: the second borrow panics and aborts the process.
- **Dialogs go through `app::modal`**, which disables our windows. A `Loc` (container + index) stays valid
  across a dialog only because of that.
- **Groups are identified by `Group::id`**, assigned at load and not saved; strip indices change on reorder.
  Groups cannot contain groups.
- After changing entries call `app::commit()` (relayout, repaint, save); for other settings, `app::persist()`.
- Lengths are 96-dpi values scaled with `layout::px`; the process is per-monitor DPI aware (`app.manifest`).
- Take mouse positions during drags from the message (`win::to_screen`), not from `GetCursorPos`.
