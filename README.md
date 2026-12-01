# SpotDesk

SpotDesk is a native desktop client for Spotify on Linux, macOS and Windows, for Free and Premium accounts. The interface started from [Spotifast](https://github.com/crmne/spotifast) and has been reworked since; Spotify authentication, services and playback come from the [SpotCore SDK](https://github.com/TharukRenuja/SpotCore), pinned to v0.2.5 in `Cargo.toml`.

![SpotDesk beta with a playlist, library and queue visible](docs/screenshot.png)

## Run it

```sh
cargo build --release --locked
./target/release/spotdesk
```

Builds need Rust 1.98 or newer. On Linux, install the X11 or Wayland development libraries and an OpenGL driver, or run `nix develop` for the full toolchain.

Choose **Sign in with Spotify** to open Spotify's sign-in window, or paste an `sp_dc` cookie under **Enter cookies instead**. Setup recommends Native (Soloist), Spotify's own player, for Premium accounts. Free accounts connect Web playback automatically without a player selection screen. Choose a player, adjust appearance and finish setup without starting music. Both get the library, search, profiles, the queue, Connect control and themes.

Onboarding uses [Sleeves](https://github.com/TharukRenuja/Sleeves)’ daily-updated wall, showing its poster until the 720p video is ready. Animation uses the app’s integrated VP9 decoder, preferring native acceleration on Windows and macOS when available. No FFmpeg or external player is required. Reduced motion keeps the poster visible.

## Features

- Home with personalized shelves, new releases, recently played, podcasts and recommendations.
- Library, playlists, folders, albums, artists, shows, episodes and radio.
- Native profile pages with editing, following and reporting.
- A queue with a manual section and a context section, drag-to-reorder and exact row removal.
- Multiple saved accounts, each with its own credentials and player choice.
- Colour modes, installed fonts, bundled themes, custom themes, accent colours and classic skins in the mini player.
- Keyboard media keys, a system tray, background playback and automatic update checks.

SpotDesk does not play local audio files, remove ads or download tracks. Native playback supports receiver equalizer settings through SpotCore; availability depends on the receiver. Experimental visualizers and MilkDrop are separate from the standard release.

Web playback uses a compatible installed browser or the optional Qt helper; browser runtimes are not bundled. Native playback downloads its receiver through SpotCore when required.

## App views

[Onboarding, appearance settings and the mini player](docs/README.md#app-views) show the current beta with demo data.

## Documentation

- [Getting started](docs/getting-started.md)
- [Using SpotDesk](docs/using-spotdesk.md)
- [Playback](docs/playback.md)
- [Appearance](docs/appearance.md)
- [The SpotCore backend](docs/spotcore.md)
- [Privacy](docs/privacy.md)
- [Troubleshooting](docs/troubleshooting.md)
- [Queue contract](docs/queue.md)

There is no website published from this repository. These Markdown files are the documentation; current release notes are maintained in GitHub releases. Files under `packaging/release-notes/` retain historical upstream notes. Contribution, check and release policy is in [CONTRIBUTING.md](CONTRIBUTING.md).

## Updates and releases

Update checks and release downloads use this fork's GitHub repository. Releases require the update-signing secret matching `assets/update-public-key.hex`. Windows packages are unsigned, and macOS bundles use ad-hoc signing without notarization. Beta releases stay outside the stable update feed. Release steps are in `CONTRIBUTING.md` and [PACKAGING.md](PACKAGING.md).

## Development

`cargo test --locked --all-targets` runs the suite, including deterministic interface tests in demo mode. `cargo fmt --all --check` and both Clippy configurations in `CONTRIBUTING.md` must pass. Report platform coverage honestly: compiling a target is not testing it.

## Attribution and licence

SpotDesk is distributed under GPL-3.0-only. The inherited Spotifast interface, skins and mini player keep their original copyright and MIT permissions in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). SpotCore has its own licence in its repository. SpotDesk is unofficial and is not affiliated with Spotify.
