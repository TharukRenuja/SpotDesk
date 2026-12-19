---
title: Privacy and saved data
description: See what SpotDesk stores on your computer and what goes to Spotify.
nav_order: 6
---

# Privacy and saved data

SpotDesk has no accounts of its own, no telemetry and no SpotDesk-operated server. You sign in to Spotify, and your music, library changes and playback requests go to Spotify.

## What stays on your computer

SpotDesk remembers your preferences, saved accounts, listening history and cached artwork. Each saved account has its own player preferences and account data.

Sign-in credentials and the Soloist key use your operating system's credential store. A session cookie should be treated like a password: never send it to someone else or include it in a screenshot or bug report.

## What connects to the internet

| Service | Why SpotDesk contacts it |
| --- | --- |
| Spotify | Sign-in, music, artwork, library, searches, lyrics and playback controls |
| Welcome background host | The welcome screen's daily background image and video, without Spotify credentials |
| GitHub | Checking for releases and downloading updates |
| Spotify devices on your network | Finding and controlling available playback devices |

Web playback uses an installed browser or an optional browser helper. Native playback downloads and runs Spotify's separate Soloist player. Both connect to Spotify. Spotify's [privacy policy](https://www.spotify.com/legal/privacy-policy/) applies to your use of its services.

Opening an external link sends it to your default browser. Automatic update checks can be turned off in Settings.

## Clear data or sign out

Use the Storage section in Settings to clear the caches offered there. Clearing a cache does not sign you out; artwork or other data may need to load again afterward. Clearing listening history removes that local history.

Use the account controls to sign out or remove a saved account. Uninstalling SpotDesk can leave settings and data behind so a later installation can use them again.

For exact folders, portable copies and older settings, see the separate [settings and files reference](_reference/settings-and-files.md). If you share logs when asking for help, read them first and remove anything private.
