# The SpotCore backend

SpotDesk does not talk to Spotify itself. It links [SpotCore](https://github.com/TharukRenuja/SpotCore), a separate Rust SDK pinned to the `v0.2.5` release tag in `Cargo.toml`, and the adapter in `src/spotcore/` converts SDK models and events into what the interface uses.

SpotCore owns authentication, Spotify's services and playback. SpotDesk owns the window, the pages, the queue presentation and the settings. When a behaviour looks wrong in the app, the first question is which side owns it.

## Sign-in

SpotCore provides both sign-in paths:

- **Interactive login** opens a dedicated window, completes Spotify's sign-in, and verifies the account before handing credentials back.
- **Cookie login** accepts an `sp_dc` session cookie, obtains access tokens from it, and renews them until the cookie expires.

Either way, the result is an account profile with web credentials. Saved accounts keep their own browser profile, credentials and player identity, and switching accounts does not start or move playback.

SpotCore stores credentials in the system credential store. Settings JSON contains no secret.

SpotDesk waits for verification and credential storage before advancing onboarding. Cancel, sign-out, account selection and shutdown interrupt an in-progress sign-in; ordinary commands wait until it finishes. Add account uses the same sign-in controls without switching the active account or moving playback.

First-run setup offers playback selection only for Premium accounts, recommending Native with Web as an alternative. Choosing a mode does not connect it until the user presses its connection button. Free accounts connect Web playback automatically after sign-in and advance to appearance when ready, with Retry on failure. Sign-in, playback setup and Add account use the built-in dark appearance rather than saved theme customizations. Appearance choices affect the miniature preview during setup and apply to the app when setup finishes; interface-size changes apply immediately. Finishing setup never starts music. The onboarding background uses [Sleeves](https://github.com/TharukRenuja/Sleeves)’ live `wall.jpg` poster and looping 720p VP9 wall video. Both refresh daily through the app’s proxy-aware HTTP client and cache; failed refreshes retain the last downloaded assets. The integrated VP9 decoder runs on a worker thread, with only the latest frame published to the interface and one converted frame cached by the decoder. It prefers native decoding (Media Foundation on Windows and VideoToolbox on macOS) and includes a software fallback. It does not launch FFmpeg or require user-installed codecs. The existing WebM download is unchanged. Decoding pauses when onboarding is hidden or unfocused and respects reduced motion. No browser engine is added, and the background never starts Spotify playback.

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

Premium Native playback settings expose the receiver's equalizer on/off preference, six adjustable bands and 22 Spotify presets through SpotCore v0.2.5. The EQ row appears directly after Streaming quality within Playback. The preset dropdown appears before the switch, and only the graph is enclosed in a card. A small loading indicator appears after the Equalizer label. When EQ is disabled, the bands are hidden and preset selection is disabled; the toggle remains available. Gains range from -12 through +12 dB; drag a graph point or focus it and press Up/Down to adjust by 0.5 dB. A drag sends its change on release. Manually adjusting a band selects Manual, including when the resulting curve matches a built-in preset. Preset changes preserve the enabled state. The SDK confirms stored settings rather than measuring audible processing. Web playback has no verified equalizer support.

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

Search, catalogue browsing, Home, saved songs and follows, playlists and covers, folders, profiles, lyrics when Spotify supplies them, queue reads and edits, device discovery and control, podcast episodes, audiobook chapters, playback speed for spoken audio, and Jam hosting on eligible accounts.

Capabilities are checked before the app shows a control, because the account, the content and the target device all restrict what is possible.

## What no Spotify client can do

- Play offline or download tracks. Streaming is the only mode.
- Remove ads, decrypt protected audio or bypass account entitlements.
- Replace Spotify audio with another source.
- Join a Jam as a guest through the SDK. Use Spotify's own app.
- Change Spotify's private data, such as pins shared with the Spotify app.
- Keep working forever against a private interface Spotify can change. When that happens, the feature waits for an SDK update.

## Versions

The dependency is pinned to a release tag, so upgrading SpotCore is a deliberate change to `Cargo.toml` and `Cargo.lock`. The SDK's own [documentation](https://github.com/TharukRenuja/SpotCore/tree/main/docs) is the authority for its behaviour; this page only summarises what that means in SpotDesk.

## Data services and Recents

SpotDesk restores a renewable HTTP services client from the selected account's saved credentials independently of its playback mode. Catalogue, Home, Browse and Recents requests prefer that client. The session API remains a fallback when HTTP credentials are unavailable; Web playback state and local player control still use the playback session.

History shows Spotify Recents rather than the app's local playback log. Entries retain Spotify's dates and parent/child groups, with consecutive standalone plays grouped by date. Expanding a group shows playable rows with the shared track menu. Recents has no search toolbar. More entries load automatically near the bottom. Reported group totals can exceed the rows loaded so far.

Web ad muting uses the same local volume path as the manual slider. The previous volume remains held until a player snapshot confirms restoration after the ad. An explicit volume change takes precedence.

## Restored Native controls

Native volume adjustments use the verified local receiver's targeted Connect control path, matching playback-mode controls instead of sending an unacknowledged Soloist socket volume command. Queue restoration reconciles saved manual occurrences against a fresh server snapshot before appending missing copies. Clearing upcoming rows resolves fresh identities, validates the receiver and current track, and checks readback rather than relying on persisted row IDs.

## Native setup readiness

The adapter allows up to two minutes for an already launched Native receiver to become ready, with a separate outer margin for activation and state readback. Web readiness keeps its one-minute limit. Interactive pairing and post-pair authentication are owned by the published SpotCore SDK, so changing the app’s readiness window does not change those SDK limits.

Native setup retries a startup or pairing timeout three times after the initial attempt, with short pauses between attempts. The screen stays on Connecting during recovery. After the fourth failed attempt, Try again starts a fresh set of attempts using the saved key. Invalid input, credential-store failures and unsupported platforms require user action instead of automatic retries. A failed save keeps the entered key available for correction; leaving setup clears that temporary entry. Cancel stops downloads, pairing, readiness waits and retry delays while keeping the signed-in account. Switching players rejects late startup events without dropping account data reads.

On Windows, Soloist and playback helper processes start without a console window. Web startup errors include the rejected candidates' causes and recovery requirements. Fresh Brave playback profiles enable Widevine even when no existing CDM installation was found; the browser still needs to obtain a compatible CDM. Browser discovery includes per-user macOS Applications folders and standard Windows Chromium installations.

Onboarding buttons share sizing, typography, state colors and keyboard focus treatment. Download progress uses actual archive byte counts through SpotCore; unknown totals use a spinner. Pairing instructions appear only during the SDK’s pairing stage. Native-key eligibility and documentation are visible beside the key form. Playback-mode changes clear the previous mode’s error, and the final screen offers reconnection after a disconnect.

## Application identity and saved preferences

SpotDesk selects `spotdesk-engine` for its Qt browser helper and `spotdesk-native`
for its downloaded native player (`.exe` on Windows). Compatible legacy Qt helper
names remain discoverable. Build the matching Qt helper using
`cmake -S host/qt -B build/qt -DSPOTCORE_ENGINE_NAME=spotdesk-engine -DSPOTCORE_APP_NAME=SpotDesk` in SpotCore,
then place the resulting executable beside SpotDesk with its required Qt runtime.
Updating the SDK revision alone does not rebuild an independently installed helper.
The Windows Qt build embeds SpotDesk ProductName and browser-engine description
when built with those options. The Qt CDP identity remains `spotcore-engine` for verification; windows retain the
SpotDesk display name. Native renaming preserves the downloaded executable bytes,
vendor notices and existing account/player data. OS firewall labels still depend
on executable metadata and signing; they are not guaranteed by the filename.

Settings remain in SpotDesk's existing platform configuration folder. Empty legacy
personal-app registration fields are omitted on save; previously saved values
remain readable and are preserved. Those fields do not configure SpotCore sign-in.
Unsupported legacy in-process audio controls remain hidden. Older files remain
readable, but obsolete decoder/output/cache fields are omitted on the next save.
Active app preferences, including Autoplay and account-scoped quality, are preserved. Streaming quality uses `engine_quality` and the
current account/player capabilities rather than the older `bitrate` field.
