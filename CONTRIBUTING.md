# Contributing to SpotDesk

SpotDesk is a native desktop Spotify client for Free and Premium accounts. It does not need a browser window to hold your library.

The project has two halves. [SpotCore](https://github.com/TharukRenuja/SpotCore) owns Spotify services and playback: sign-in, Spotify's data services, the Web Player, and Spotify's own player through Soloist. This repository owns the desktop app: the interface, the library views, the queue, history, search, themes and skins.

What SpotDesk is for:

- Managing a Spotify library: saved songs, playlists, albums, artists, episodes, and what other people share with you.
- Listening the way you want: queue handling, playback speed, lyrics, the mini player, and control of another device over Connect.
- Making the app yours: themes, light and dark palettes, accent colours, and skins. Customisation is a goal, not an accident.
- Plugins, later. The shape is not designed yet, so do not build against a guess.

An account's tier decides which playback surface works. Spotify limits some of them, and the app reports the limit rather than hiding the feature. The library, the queue, Connect and the customisation work for every account.

## Build from source

Release downloads and everyday setup are covered in [Getting started](docs/getting-started.md). These instructions are for building or developing SpotDesk yourself.

Use Rust 1.98 or newer. On Linux, install the X11 or Wayland development libraries and an OpenGL driver; the Ubuntu CI runners use `libxkbcommon-dev`, `libwayland-dev` and `libgl1-mesa-dev`. `nix develop` provides the development environment on a Nix host.

```sh
git clone --branch main https://github.com/TharukRenuja/SpotDesk
cd SpotDesk
cargo build --release --locked
```

Run `./target/release/spotdesk` on Linux or macOS, or `.\target\release\spotdesk.exe` in Windows PowerShell. To install through Cargo instead, use `cargo install --git https://github.com/TharukRenuja/SpotDesk --branch main --locked`.

To inspect the interface with sample data, run `cargo run --locked --features demo -- --demo`. Demo mode does not sign in or control Spotify playback, but it can download public artwork. The [settings and files reference](docs/_reference/settings-and-files.md#demo-mode) covers screenshot options. Keep visual review evidence in a pull request; documentation images must be referenced by the documentation.

## Boundaries

Some limits come from Spotify or from the libraries underneath:

- Spotify audio comes from Spotify. Substituting another catalogue, such as YouTube, Piped or `yt-dlp`, is out of scope.
- No DRM bypass, scraping, or impersonating a capability. Proposals that depend on one are closed.
- No bundled browser engine, no telemetry, no SpotDesk-operated service.

[The SpotCore backend](docs/spotcore.md) lists what each Spotify surface offers and the requests none of them can serve. Answer a request from there instead of re-litigating it.

## Before opening an issue

Search open and closed issues first. For a bug, use the bug form and include the log and the exact steps. A report without enough information to reproduce it may be closed.

For a feature, explain the user problem. Discuss a large change in an issue before writing code. Existing code does not guarantee that a feature fits.

## Design principles

1. **Native and fast.** Startup time, idle work, memory use and binary size are product features. Keep the UI thread free of network and disk waits.
2. **Defaults first, customisation when it is the point.** A good default serves everyone; a theme, an accent or a keyboard shortcut serves the people who want something else. Both are welcome.
3. **Honest integrations.** Use the services and players Spotify provides for what they support. Do not silently replace one service with another.
4. **Cross-platform by default.** Linux, macOS and Windows are supported products. Platform code stays behind `cfg` or a target module, and the other targets keep compiling.
5. **Small dependency surface.** A new crate needs a concrete benefit worth its build time, binary size, maintenance and security cost.
6. **Visible failure, private data.** Errors are actionable, rate limits are respected, credentials never reach a log.

## Architecture

- `src/ui/` draws views and emits `Action`s. Actions are applied after drawing in `src/app.rs`. A borrowed view never mutates application state.
- Network and playback work belongs on the runtime in `src/backend.rs`, `src/sdk_runtime.rs` or `src/spotcore/`, never as a blocking call on the UI thread.
- Anything that waits for the disk goes through `fastframe_file`. Encode on the UI side and hand the bytes to its `Writer`. Its guard panics in debug builds.
- Settings and state files stay readable, backward compatible, and atomically written.
- The interface is optimistic. A control shows its result the moment it is used, and a lagging answer never undoes what the user just did.
- Read `docs/spotcore.md` before changing authentication, requests, credentials or network behaviour, and `docs/queue.md` before touching the queue. Its rules are a contract and its tests enforce them.

Dependencies come from their package registry, or from a repository the maintainer controls under `github.com/TharukRenuja/` or `github.com/crmne/`. CI fails on any other git source. Adding or changing one needs the maintainer's approval.

## Settings

Customisation is part of the product, so a new setting is welcome when it serves a real need. Its shape still matters: one clear control, a sensible default, and a label and description a reader understands without the code.

Discuss a new setting in an issue first. A pull request that adds a field to a `Settings` struct in `src/settings.rs` stays blocked until the maintainer approves it, because CI enforces that gate.

## Pull requests

Keep each pull request to one change. Explain why it belongs in SpotDesk, what changed, and how you tested it. Avoid unrelated formatting, refactors and mechanical rewrites.

Include tests for behaviour that can regress. UI changes include before and after screenshots or a short recording in the pull request, never committed to the repository; demo mode makes them reproducible. User-visible behaviour, settings, files or network access are documented in the same pull request.

`main` has a linear history. Outside pull requests are squash-merged into one focused commit with contributor credit; merge commits are not accepted. Maintainer work is committed directly on `main`, one topic per commit, each compiling and passing the checks on its own. Do not rewrite published history without explicit maintainer approval.

The same rules apply to every change, however it was written. The author must understand every line and answer review comments with specific reasoning.

By contributing, you agree that your contribution is licensed under GPL-3.0-only, the licence this repository carries.

## Checks

Run what CI runs before submitting:

```sh
python3 .github/scripts/test-policy-checks.py
python3 .github/scripts/check-dependency-sources.py
python3 .github/scripts/check-review-evidence.py
python3 packaging/test-launchers.py
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo test --locked --all-targets --all-features
cargo test --locked --all-features --doc
RUSTDOCFLAGS='-D warnings' cargo doc --locked --all-features --no-deps
```

Linux needs the windowing development libraries listed under [Build from source](#build-from-source), and `nix develop` provides the full environment. The command compatibility test also needs `dbus-run-session`, so it uses a private bus.

Credential-storage changes also need a native store round trip, with the desktop keyring unlocked:

```sh
cargo test --locked --lib credentials::tests::native_store_round_trip -- --ignored --exact
```

The ordinary suite uses an isolated fake store and never reads a real grant. Demo mode skips credential restoration.

Translation changes also need `.github/scripts/update-translations.sh --check`, with GNU gettext tools. Run it without `--check` when source strings change, and review fuzzy or missing entries. Normal Cargo builds compile the catalogs without gettext.

When `Cargo.lock` or `flake.nix` changes, verify `nix build .#default` on a Nix host or wait for the Nix CI job. The package reads `Cargo.lock` directly.

Report platform coverage honestly. A target that was compiled was not tested.

## Releases

Bump `Cargo.toml` and the Flatpak metainfo together, update the lockfile, and save reviewed notes in a GitHub draft release for the matching tag. Wait for every required CI job on main, then push the `v*` tag. The release workflow verifies the draft, reruns CI, signs the checksum manifest and publishes the artifacts with those notes. Tags such as `v0.9.0-beta.1` are prereleases. Do not commit private signing keys. Windows packages are unsigned and macOS bundles use ad-hoc signing without notarization. Packaging details are in `PACKAGING.md`.
