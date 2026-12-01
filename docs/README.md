# SpotDesk documentation

SpotDesk is a native desktop client for Spotify on Linux, macOS and Windows. It works with both Free and Premium accounts. The interface started from Spotifast and has been reworked substantially; Spotify authentication, services and playback come from the [SpotCore SDK](https://github.com/TharukRenuja/SpotCore).

![SpotDesk playlist with the library, queue and player visible](screenshot.png)

## App views

These captures use the beta's demo data, not a signed-in user's library.

### Onboarding

Offline demo with the background fallback visible.

![SpotDesk onboarding](assets/images/onboarding.png)

### Appearance

![SpotDesk appearance settings](assets/images/appearance.png)

### Mini player

The inherited Winamp-style skin keeps its original artwork and branding.

![SpotDesk mini player](assets/images/winamp.png)

## Documentation

- [Getting started](getting-started.md): requirements, build, first run and sign-in.
- [Using SpotDesk](using-spotdesk.md): navigation, library, search, queue and shortcuts.
- [Playback](playback.md): Web Player, Soloist, devices and account tiers.
- [Appearance](appearance.md): colour modes, themes, accent colours, system fonts and mini player skins.
- [The SpotCore backend](spotcore.md): what the SDK provides, and what no Spotify client can do.
- [Privacy](privacy.md): what stays on your computer and what reaches Spotify.
- [Troubleshooting](troubleshooting.md): logs and common failures.
- [Queue contract](queue.md): the rules the queue code and its tests follow.

For build, contribution and release policy, read [CONTRIBUTING.md](../CONTRIBUTING.md). This repository does not publish a website; these Markdown files are the documentation.
