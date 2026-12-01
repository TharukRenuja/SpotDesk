# Troubleshooting

Most problems leave a message in the app and a line in the log. Start there.

## Logs

| File | Where |
| --- | --- |
| `spotdesk.log` | `~/.local/state/spotdesk/` on Linux, the state folder on macOS, `%LOCALAPPDATA%\tharukrenuja\spotdesk\data\` on Windows |
| `panic.log` | Beside `spotdesk.log`, written after a crash |

Logs never contain credentials. Read them before sharing, and include the last run in a bug report.

## Sign-in does not finish

- **The window does not open.** SpotCore needs the system to allow opening a window and following links. Check that the app is not blocked by a sandbox, then try again.
- **The window closed too early.** Start over from the sign-in screen. A half-finished login leaves nothing saved.
- **The cookie is rejected.** `sp_dc` cookies expire. Copy a fresh one from a signed-in Spotify web session and paste it again.
- **A saved account cannot be restored.** The sign-in screen offers **Retry** and **Sign out**. Signing out removes that account's saved credentials so you can add it again.
- **Saving fails.** The login window stays open and shows the reason. Copy it into your bug report.

## Spotify asks the app to slow down

Spotify limits how often a session can read data. When the app has to wait, a spinner appears in the top bar and some pages take longer to load. Hover the spinner to see what is waiting.

Give it a minute and try again. Signing out, clearing the cache or reinstalling does not change Spotify's limit. If the same request keeps failing for hours, include the log in a report.

## Playback does not start

### Web Player

Web playback needs a browser engine with Widevine and AAC support. SpotDesk does not bundle one. If none is installed, the app reports that no compatible engine was found.

The error lists why each candidate failed. A missing executable, an engine that exits before connecting, and missing Widevine/AAC need different fixes. For Brave, enable Widevine in the browser settings and let it finish installing before retrying if DRM is still unavailable. A detected browser alone does not prove that protected playback is ready.

Install a Chromium-family browser that supports Widevine, or use a Spotify desktop or mobile app on the same account and control it from SpotDesk. The device picker in the player bar is enough; local playback is optional.

### Soloist

Soloist needs a Premium account, a valid API key and a supported platform. Check the following:

- The key belongs to the same Spotify account that is signed in.
- The platform is Linux x86_64 or ARM64, Windows x86_64, or macOS on Apple Silicon. Intel Macs can use Web playback only.
- During first-time pairing, Spotify's desktop app was open on the same network and the **SpotDesk** player was selected in its device list.
- Spotify has not signed the player out. If it has, the app says so and offers to reconnect.

### Audio key refused

Spotify sends audio encrypted and hands the player a key for each song. If it refuses the key, sign-in and the library still work but nothing plays. This is Spotify's decision and happens to other third-party players too. Changing audio settings, clearing the cache or reinstalling will not change it.

Wait and try again, or use Web playback or another Spotify device.

## Updates

SpotDesk checks GitHub for a new release once a day. If an update cannot be downloaded or verified:

- Check that the computer can reach GitHub.
- Turn **Automatic update checks** off and on to retry.
- A release signed with a different key will not be accepted. Use a build from the same source as your installed copy.

## Themes and skins

- A theme file that cannot be read is skipped and the last working colours stay. Check that the file is valid JSON and that each mode lists its colours.
- A skin whose main window bitmap is missing is shown by name and can still be selected. Missing pieces are drawn with the default skin.
- Skins with EQ, spectrum or MilkDrop panels are drawn, but those effects do not work. This is expected.

## Reporting a bug

Include:

- The SpotDesk version from **Settings → Updates & About**.
- Your operating system and whether you use Web playback or Soloist.
- The steps that reproduce the problem.
- `spotdesk.log`, and `panic.log` if the app crashed.

Open the issue form in the repository. Problems inside the SDK itself belong in the SpotCore repository.

## Native setup times out

Keep Spotify's mobile or desktop app open on the same account and network, and select SpotDesk in its device picker when it appears. SpotDesk quietly retries a timeout three times. If connection still fails, choose Try again to reuse the saved key, correct the key if needed, or choose Web playback. Cancel stops the current connection attempt. Credential-store errors need the store unlocked before retrying.

## Onboarding background stays still

The poster appears while the WebM wall downloads and its decoder starts. Reduced motion intentionally keeps the poster; animation pauses when the window is unfocused, minimized or onboarding is hidden. SpotDesk includes VP9 decoding and needs no FFmpeg installation. For a download or decode failure, the app remains usable with the poster and records `Sleeves video unavailable` in its log. The original VP9 WebM asset is used without conversion to MP4.

## Sign-in keeps loading

The Spotify window closes after SpotDesk verifies and saves the account. Closing
that window before verification finishes returns you to the sign-in choices.
Verification stops after three failed requests and reports the error; a network
or credential-store delay no longer leaves the dialog waiting indefinitely.
The close control in the Add account dialog cancels the current attempt without
signing out your existing account.
