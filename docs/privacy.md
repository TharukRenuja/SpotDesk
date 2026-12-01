# Privacy

SpotDesk has no accounts of its own, no telemetry and no server. Your data stays on your computer, except for Spotify requests, artwork downloads and update checks.

## Stored on your computer

| Data | Location | Notes |
| --- | --- | --- |
| Settings | `config/settings.json` | Preferences, layout, theme choice, device name |
| Sign-in state | System credential store | Spotify credentials and the Soloist API key |
| Account profiles | `state/spotcore/` | Per-account service state, browser profile and player identity |
| History | `state/accounts-history/` | Per-account listening history; older `history.json` is migration data |
| Caches | `cache/` | Artwork and metadata, safe to delete |
| Log | `state/spotdesk.log` | Diagnostics, never credentials |
| Crash log | `state/panic.log` | Written after a crash |

The exact folders follow each platform:

- **Linux:** `~/.config/spotdesk/`, `~/.local/state/spotdesk/` and `~/.cache/spotdesk/`.
- **macOS:** `~/Library/Application Support/SpotDesk/`.
- **Windows:** `%APPDATA%\SpotDesk\config\` for settings, with state under `%LOCALAPPDATA%\SpotDesk\data\`, or a `spotdesk-data` folder beside a portable executable.

Older platform folders are migrated when possible; a failed migration retains the previous paths. The startup log records the folders actually in use. Portable copies use their own `spotdesk-data` folder.

`settings.json` stores active app preferences. Obsolete in-process decoder, output, buffer and audio-cache settings are accepted from older files but omitted on save. The account-specific `engine_quality` preference is distinct from the legacy `bitrate` field and is saved only after confirmation. Settings do not contain Spotify credentials.

Deleting settings resets preferences. Signing out removes the account's credentials and player state.

## What leaves the computer

- **Spotify.** Sign-in, library reads, searches, playlist edits, profiles, lyrics, playback control and queue changes all go to Spotify under your account. Spotify's [privacy policy](https://www.spotify.com/legal/privacy-policy/) applies to that data.
- **Spotify's media and services.** Library artwork and audio come from Spotify's own hosts.
- **Onboarding artwork.** The background fetches Sleeves’ current poster and 720p video from `tharukrenuja.github.io/sleeves/`. They refresh daily and are cached under `cache/sleeves/`; failed refreshes keep the previous assets. These requests use the app’s proxy configuration and carry no Spotify credentials or account data. The wall’s album artwork originates from Apple Music charts, but SpotDesk does not contact Apple for this background.
- **A browser host.** Web playback runs Spotify's Web Player with Spotify's DRM. SpotDesk does not embed a browser engine and sends it nothing beyond the playback session.
- **Soloist.** Enabling Soloist makes SpotCore download Spotify's separate player and run it. That player connects to Spotify on its own. SpotDesk does not log the API key or the player's output.
- **GitHub.** Once a day SpotDesk asks GitHub for the latest release, unless automatic update checks are turned off. Downloading an update also fetches a file from GitHub. No Spotify data is sent.
- **Your local network.** Spotify Connect device discovery uses the LAN. SpotDesk talks to a device only after you choose it.

Opening a link from the app hands it to your default browser. Nothing else is contacted.

## Credentials

SpotDesk never asks for your Spotify password. Sign-in happens on Spotify's own page, and only the resulting credentials are stored. An `sp_dc` cookie is an alternative and should be treated exactly like a password: anyone who has it can act as your Spotify session.

Credentials go to the operating system's credential store, not to `settings.json`. Errors and logs omit their values.

## Clearing data

Settings shows the size of each cache and can clear it. Clearing a cache only makes the next load slower. Signing out is the way to remove credentials. Uninstalling the app leaves the folders above behind; delete them yourself if you want a clean removal.
