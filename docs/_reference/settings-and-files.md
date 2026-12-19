---
title: Settings and files reference
description: Current file locations, settings compatibility and developer commands.
nav_order: 0
---

# Settings and files reference

For everyday help, start with [Privacy](../privacy.md), [Appearance](../appearance.md) or [Troubleshooting](../troubleshooting.md). This page describes the current SpotCore-backed app for contributors and advanced users.

## Where things live

SpotDesk separates configuration, durable state and disposable caches. Default locations are:

| Platform | Configuration | State | Cache |
| --- | --- | --- | --- |
| Linux | `~/.config/spotdesk/` | `~/.local/state/spotdesk/` | `~/.cache/spotdesk/` |
| macOS | `~/Library/Application Support/SpotDesk/` | `~/Library/Application Support/SpotDesk/` | `~/Library/Caches/SpotDesk/` |
| Windows | `%APPDATA%\SpotDesk\config\` | `%LOCALAPPDATA%\SpotDesk\data\` | `%LOCALAPPDATA%\SpotDesk\cache\` |

Linux XDG variables can override the defaults. On Windows and macOS, older SpotDesk folders are migrated where possible; if migration fails, SpotDesk retains the previous paths. Startup logs identify the locations actually selected. See `src/paths.rs` for discovery and migration rules.

| Data | Relative location | Notes |
| --- | --- | --- |
| App preferences | `config/settings.json` | Active app preferences; no Spotify password or session cookie |
| Per-account UI preferences | `state/accounts-ui/` | Includes account-scoped player preferences |
| Per-account history | `state/accounts-history/` | Local listening history; `history.json` is an older migration source |
| Saved app session | `state/session.json` | Session and resume state |
| Spotify integration data | `state/spotcore/` | Account and player state, browser profiles and integration metadata |
| Skins | `config/skins/` | Installed Winamp and Windows Media Player skins |
| Themes | `config/themes/` | Bundled and custom theme files |
| App caches | `cache/` | Artwork, lyrics, account library data, skin previews and the welcome-screen wall |
| Logs | `state/spotdesk.log`, `state/panic.log` | Review for private information before sharing |

The `config`, `state` and `cache` prefixes describe the three selected roots, not necessarily subdirectories of one folder. Do not treat the whole state directory as a cache. Credential storage is managed separately through the operating system's credential store; use the app's account controls for sign-out and removal.

### Portable copies

A Windows portable copy keeps its own configuration, state and caches under `spotdesk-data` beside the executable. The first portable launch can adopt settings and state from the installed copy. The app reports its chosen paths in the startup log. Keep the folder if you want that portable copy's preferences and session to survive an upgrade.

## settings.json

The settings file is JSON with defaults for absent fields. Older files remain readable. Make a backup and close SpotDesk before editing it by hand, so a running copy does not overwrite the change.

Active app preferences include appearance, fonts, shortcuts, library arrangement, window behaviour, skin selection and Autoplay. Account-specific playback preferences are restored for the active account; editing the global file alone is not a reliable way to change another saved account's player.

The confirmed streaming-quality preference is `engine_quality`. It is separate from the inherited `bitrate` setting and is saved only after Spotify confirms a requested change. Quality choices follow the current account and player. Native quality is read from receiver preferences; a quality selection alone does not prove the delivered audio format.

The following inherited in-process settings are accepted when reading older files but omitted on the next save: `bitrate`, `normalisation`, `gapless`, `audio_device`, `audio_buffer_ms`, `audio_cache`, `audio_cache_mb` and `local_files_folder`. They do not configure SpotCore's decoder, output or caching. Valid app preferences are preserved.

Old skin EQ and balance preferences describe those skin controls; they do not control the Native receiver's equalizer.

The mini player prefers a reported Web stream bitrate. Otherwise it uses nominal display values for the confirmed quality flag: Low 24, Normal 96, High 256 and Very high 320 kbps. These are display conventions, not guaranteed codec rates.

Automatic, unknown and lossless flags have no fixed fallback; unreported sample rates and rates for unrelated playback devices show dashes in classic skins. Reports refresh when playback starts or changes track, and periodically during playback. Pending reads do not replace confirmed information.

Legacy personal Spotify app-registration fields are retained only for compatibility and do not configure current SpotCore sign-in. Do not put session cookies or keys in `settings.json`.

Custom Spotify proxy changes currently require SDK support and report an error instead of claiming success. The app's own HTTP requests use its proxy configuration. See `src/settings.rs` and `src/sdk_runtime.rs` before changing proxy persistence or runtime behaviour.

## Command line

Run `spotdesk --help` for the commands supported by your build. Running `spotdesk` without a command opens the app. Control commands are forwarded to the running instance.

```sh
spotdesk play-pause
spotdesk next
spotdesk volume 50
spotdesk now-playing
```

On Linux, desktop media integration uses the `spotdesk` player identity; for example, `playerctl --player=spotdesk play-pause`. Use the app's **Keyboard shortcuts** dialog for current shortcuts rather than inferring bindings from command names.

## Demo mode

Build with `--features demo`, then pass `--demo` to use sample data without authenticating or controlling Spotify playback. Public sample artwork can still download.

```sh
cargo run --locked --features demo -- --demo
cargo run --locked --features demo -- --demo --demo-page playlist:pl1 --demo-show queue --demo-size 1280x800 --demo-shot /tmp/spotdesk-demo.png
```

`--demo-shot` saves the app's rendered window and exits. `--demo-shot-delay` gives artwork time to load. `--demo-data` selects a separate data directory. Consult `--help` for the available pages, UI states and capture options. Keep demo captures clearly labelled. The default synthetic library uses placeholder artwork.

Use `--demo-show public-library` to open an excerpt from Mindscapes, a collaborative playlist, alongside Spotify playlists, an album, four artists, a podcast, and an audiobook in the sidebar. The queue follows the featured excerpt. The demo uses public track metadata and fetches covers from Spotify’s artwork CDN and the demo avatar from Tharuk Renuja’s public GitHub profile.

## Home shelves

Home shows recommendations and collections available for the current account. Preferences can hide supported shelves; availability and failed requests are separate from visibility. Stats owns the top-artist and top-song views. See `src/home_feed.rs` and the Home state in `src/model.rs` when changing caching or request behaviour.

## Custom themes

Use the separate [theme-system reference](theme-system.md) for file formats, semantic colours, style companions, mode pairs, reload behaviour and examples. The folder button beside the appearance picker opens the current themes directory.

### Follow an Omarchy theme

Where Omarchy integration is available, Follow system can use its palette. Custom theme files and edited templates are preserved; the theme-system reference describes the integration and reload rules.

## Spotify Soloist

Native playback uses Spotify's separate Soloist software through SpotCore. Premium, a personal key and a supported platform are required. SpotCore owns download and startup; SpotDesk owns setup progress, retries and user-facing recovery. See [SpotCore integration](../spotcore.md) for current capabilities and helper identity.

## Web advertisement volume

Where available, muting advertisement audio changes volume; it does not remove advertisements or bypass account restrictions. It is separate from the old in-process audio settings. Follow confirmed receiver state and restore the previous volume rather than guessing at a new level.
