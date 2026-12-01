# Playback

SpotDesk plays Spotify audio with Spotify's own components. It never decrypts audio, removes ads, or changes what your account is allowed to play.

## Two local players

| Player | What it is | Who can use it |
| --- | --- | --- |
| **Web Player** (`Engine`) | Spotify's Web Player in a browser host, with Spotify's DRM | Free and Premium |
| **Soloist** (`Native`) | Spotify's own player for third-party apps | Premium only |

Both players appear in Spotify Connect as this computer, so other Spotify apps can see and control them. Only one local player runs for the active account.

Web playback needs a compatible browser engine with Widevine and AAC support on your system. SpotDesk uses the engine SpotCore finds; it does not bundle a browser or Widevine. If none is available, the app reports the failure and you can still control another Spotify device.

Soloist is downloaded by SpotCore from Spotify when you enable it. It is Spotify's separate software, under Spotify's own terms, and it is not part of this repository.

## Choosing a player

The first sign-in offers the choice:

- **Premium:** **Choose playback** offers Native and Web cards. For Native, enter your personal Soloist API key, or use a saved key, then choose **Connect Native** in the footer. The key’s info icon links to Spotify’s [Soloist documentation](https://developer.spotify.com/documentation/soloist). Select Web and choose **Connect Web** to use the Web Player instead.
- **Free:** the Web Player is prepared automatically.

While Native playback downloads, open Spotify’s mobile or desktop app. When **SpotDesk** appears in its device picker, select it and keep Spotify open while setup verifies the connection. Later launches reuse the saved session. An interrupted setup resumes on the next launch.

Change the player later per account: open the account menu, edit the active account, and pick **Engine** or **Native**. Native is locked for accounts that are not Premium. Switching to Native asks for a Soloist key if the account does not have one saved.

## Controls

The player bar controls play, pause, previous, next, seek, shuffle, repeat and volume. The device picker moves playback to another Spotify Connect target, including phones, speakers and TVs. Controls are enabled only when the current account, content and target allow them.

For podcast episodes and audiobook chapters, the bar shows playback speed, **−15** and **+15** second buttons in place of shuffle and repeat. Speed changes apply to the playing device, including a remote one. Music keeps its usual controls.

Media keys and the system tray control the local player. Closing the window keeps playback running by default; **Keep music playing when the window closes** in Settings changes that.

## Settings

**Settings → Playback & Storage** holds the playback options:

- **Device name**: how this computer appears in Spotify Connect.
- **Streaming quality**: a preference for the Web Player. Spotify decides the delivered format and bitrate, so the label is not a guarantee. Quality changes are not offered for Soloist because its API does not report or accept them here.
- **Normalize volume**, **Autoplay** and **Gapless playback**.
- **Audio cache**, with **Clear audio** to remove downloaded playlist and track data.
- **Enable playback here** when the local player is not connected.

Some options apply only after local playback restarts. The app shows **Apply and restart playback** when that is needed.

## What playback cannot do

- Play offline, download tracks for later, or remove ads.
- Bypass an account's entitlements or Spotify's copy protection.
- Report a lossless format. Soloist may carry lossless audio, but its API does not say what was delivered.
- Play local audio files, including Spotify's Local Files playlist.
- Take over a Jam as a guest. Hosting works; joining does not.

Platform limits are listed in [The SpotCore backend](spotcore.md#platforms).
