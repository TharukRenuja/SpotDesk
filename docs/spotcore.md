---
title: The SpotCore backend
description: Understand how SpotCore provides Spotify sign-in, data and playback.
nav_order: 7
---

# The SpotCore backend

SpotDesk uses [SpotCore](https://github.com/TharukRenuja/SpotCore), an unofficial Spotify SDK written in Rust. The [SpotDesk adapter](../src/spotcore/) converts SDK models and events for the interface.

**SpotCore owns Spotify authentication, services and playback**. SpotDesk owns the window, the pages, the queue presentation and the settings. When a behaviour looks wrong in the app, the first question is which side owns it.

## Sign-in

SpotCore provides both sign-in paths:

- **Interactive login** opens a dedicated window, completes Spotify's sign-in, and verifies the account before handing credentials back.
- **Cookie login** accepts an `sp_dc` session cookie, obtains access tokens from it, and renews them until the cookie expires.

Either way, the result is an account profile with web credentials. Saved accounts keep their own browser profile, credentials and player identity, and switching accounts does not start or move playback.

SpotCore stores credentials in the system credential store. Settings JSON contains no secret.

SpotDesk waits for verification and credential storage before advancing onboarding. Cancel, sign-out, account selection and shutdown interrupt an in-progress sign-in; ordinary commands wait until it finishes. Add account uses the same sign-in controls without switching the active account or moving playback.

### First-run setup

| Step | What happens |
| --- | --- |
| **Connect playback** | Free accounts connect Web automatically after sign-in. Premium accounts choose **Native** or **Web** and select the matching connection button. |
| **Choose an appearance** | The setup screens use the built-in dark theme. Your choices appear in the preview and apply when setup finishes. Interface size changes immediately. |
| **Start listening** | Setup opens the library. Choose something to play when you’re ready. |

### Welcome background

SpotDesk checks daily for an updated welcome poster and looping 720p VP9 video through its proxy-aware HTTP client. If a refresh fails, it keeps the previous copies.

A worker thread decodes the video, publishing only the latest frame and caching one converted frame. It prefers native decoding on Windows and macOS and includes a software fallback. The player uses an integrated decoder and needs no separate FFmpeg installation. Video pauses when onboarding is hidden or unfocused and respects **Reduce motion**.

## Run modes

| Mode | What it does | What it needs |
| --- | --- | --- |
| Services | Reads Spotify data and controls another Connect device | A session, no local player |
| Web playback | Plays audio on this computer with Spotify's Web Player | A session, a compatible browser engine, Widevine and AAC |
| Native playback | Plays audio on this computer with Soloist | Premium account, a Soloist API key, a supported platform |

The app keeps one session for the account and switches modes per account. Playback state, queue reads and edits all go through the same session.

## Tiers

| Feature | Free | Premium |
| --- | --- | --- |
| Library, search, profiles and playlist edits | Yes | Yes |
| Control another Connect device | Yes, within Spotify's limits | Yes |
| Local Web playback | Yes, with ads | Yes |
| Local Soloist playback | No | Yes |
| Host a Jam | No | Yes, with a Connect receiver |

A selected audio quality is a preference. Spotify decides what is delivered, and Soloist's API does not report the format. Native quality choices come from the current account and receiver capabilities; Web choices stay within the account tier. Changes wait for Spotify's readback before being accepted.

### Native equalizer

Supported Premium Native players offer **six adjustable bands** and **22 Spotify presets** in **Settings → Playback & Storage**, just below **Streaming quality**. The equalizer shows a loading indicator while it reads the receiver’s settings.

- **Enable or disable** the equalizer with its switch. Disabling hides the bands and disables preset selection.
- **Choose a preset** to apply its settings while preserving the current on/off state.
- **Adjust a band** by dragging its point or pressing **Up** or **Down** when it’s focused. The range is −12 to +12 dB with 0.5 dB keyboard steps. Drag changes are sent on release. Manual adjustments select **Manual**, even if the curve matches a preset.

SpotCore confirms the stored receiver settings. Equalizer support is verified for supported Native receivers.

## Platforms

| Platform | Data and remote control | Web playback | Soloist |
| --- | :---: | :---: | :---: |
| Linux x86_64 and ARM64 | Yes | Yes | Yes |
| Linux ARMv7 | Yes | Yes | Yes |
| Windows x86_64 | Yes | Yes | Yes |
| macOS Apple Silicon | Yes | Yes | Yes |
| macOS Intel | Yes | Yes | No |

Web playback is only as good as the browser engine, DRM and codecs installed on the machine. SpotDesk does not ship a browser runtime or Widevine, so a system without a compatible engine can read Spotify data and control other devices but cannot play locally.

## What the SDK provides

Search, catalogue browsing, Home, saved songs and follows, playlists and covers, folders, profiles, lyrics when Spotify supplies them, queue reads and edits, device discovery and control, podcast episodes, audiobook chapters, playback speed for spoken audio, and direct Jam hosting and joining on eligible accounts.

Capabilities are checked before the app shows a control, because the account, the content and the target device all restrict what is possible.

## SpotDesk playback limits

- Play offline or download tracks. (**Streaming is the only mode**)
- Remove ads, decrypt protected audio or bypass account entitlements.
- Replace Spotify audio with another source.
- Change Spotify's private data, such as pins shared with the Spotify app.
- Keep working forever against a private interface Spotify can change. When that happens, the feature waits for an SDK update.

## Versions

The dependency is pinned to a release tag, so upgrading SpotCore is a deliberate change to `Cargo.toml` and `Cargo.lock`. The SDK's own [documentation](https://github.com/TharukRenuja/SpotCore/tree/main/docs) is the authority for its behaviour; this page only summarises what that means in SpotDesk.

## Data services and Recents

SpotDesk restores a renewable HTTP services client from the selected account's saved credentials independently of its playback mode. Catalogue, Home, Browse and Recents requests prefer that client. The session API remains a fallback when HTTP credentials are unavailable; Web playback state and local player control still use the playback session.

History shows Spotify Recents rather than the app's local playback log. Entries retain Spotify's dates and parent/child groups, with consecutive standalone plays grouped by date. Expanding a group shows playable rows with the shared track menu. Recents has no search toolbar. More entries load automatically near the bottom. Reported group totals can exceed the rows loaded so far.

Web ad muting uses the same local volume path as the manual slider. The previous volume remains held until a player snapshot confirms restoration after the ad. An explicit volume change takes precedence.

## Restored Native controls

Native volume adjustments use the verified local receiver's targeted Connect control path, matching playback-mode controls instead of sending an unacknowledged Soloist socket volume command. Queue restoration reconciles saved manual occurrences against a fresh server snapshot before appending missing copies.

Clearing upcoming rows resolves fresh identities, validates the receiver and current track, and checks readback rather than relying on persisted row IDs.

## Native setup readiness

The adapter allows up to two minutes for an already launched Native receiver to become ready, with a separate outer margin for activation and state readback. Web readiness keeps its one-minute limit. Interactive pairing and post-pair authentication are owned by the published SpotCore SDK, so changing the app’s readiness window does not change those SDK limits.

**Retry and cancel behaviour**

- **Timeout** — The screen stays on **Connecting** through up to three automatic retries. After four failed attempts, **Try again** starts a fresh set using the saved key.
- **Input, credential or platform error** — These need user action. If saving fails, the key remains in the form for correction. Leaving setup clears that entry.
- **Cancel or switch players** — Cancel stops downloads, pairing, readiness waits and retry delays while keeping the account signed in. Switching players discards late startup events from the previous player and keeps account data reads running.

On Windows, Soloist and playback helper processes start without a console window. Web startup errors include the rejected candidates' causes and recovery requirements. Fresh Brave playback profiles enable Widevine even when no existing CDM installation was found; the browser still needs to obtain a compatible CDM. Browser discovery includes per-user macOS Applications folders and standard Windows Chromium installations.

Onboarding buttons share sizing, typography, state colors and keyboard focus treatment. Download progress uses actual archive byte counts through SpotCore; unknown totals use a spinner. Pairing instructions appear only during the SDK’s pairing stage. Native-key eligibility and documentation are visible beside the key form.

Playback-mode changes clear the previous mode’s error, and the final screen offers reconnection after a disconnect.

## Application identity and saved preferences

### Helper names and builds

| Component | Executable name |
| --- | --- |
| Qt browser helper | `spotdesk-engine` |
| Downloaded Native player | `spotdesk-native` |

On Windows, both use `.exe`. SpotDesk can still discover compatible Qt helpers with legacy names.

To build the named Qt helper, run this in the SpotCore checkout:

```sh
cmake -S host/qt -B build/qt -DSPOTCORE_ENGINE_NAME=spotdesk-engine -DSPOTCORE_APP_NAME=SpotDesk
```

Place the built helper beside SpotDesk with its Qt runtime. Rebuild an independently installed helper when needed after an SDK upgrade.

The Windows Qt build includes SpotDesk product metadata while keeping the `spotcore-engine` CDP identity for verification. The Native rename preserves the executable bytes, vendor notices and account/player data. Firewall labels depend on the operating system, executable metadata and signing.

### Settings migration

- **Location and active preferences** — SpotDesk keeps its platform configuration folder, Autoplay and account-specific quality preferences.
- **Personal-app fields** — Previously saved values remain readable and are preserved. Empty fields are omitted. SpotCore manages sign-in independently of those fields.
- **Audio fields** — Obsolete decoder, output and cache fields are dropped on the next save. Streaming quality uses `engine_quality` and current receiver capabilities.
