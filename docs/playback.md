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

**Settings → Playback & Storage** shows streaming quality and, for supported Premium Native receivers, the receiver equalizer. Quality choices come from the active account and receiver. A change is saved only after Spotify confirms it. A lossless quality preference or eligibility flag does not prove that the current stream is lossless.

The mini player's bitrate display uses the last reported Web stream bitrate when available. Otherwise it derives a nominal display value from the confirmed quality preset: Low 24, Normal 96, High 256 and Very high 320 kbps. These preset values are display conventions, not measurements of the delivered codec or bitrate. Automatic, unknown and lossless presets have no fixed fallback bitrate. Rates for another device and unreported sample rates stay blank. Pending or failed quality changes do not replace the last confirmed display.

**Settings → General** includes the Connect device name and Autoplay. A name change requires **Apply and restart playback**. Autoplay controls SpotDesk's continuation when a locally started list ends; it does not change another receiver's preferences. Closing the window and start-at-login options also live here.

SpotCore owns decoding, output selection and audio buffering. SpotDesk does not offer the old in-process normalization, gapless, output-buffer, audio-cache-limit or local-files controls. Editing their legacy JSON fields does not configure SpotCore. Artwork and other app caches remain available under Storage.

Custom proxy changes are not applied to the Spotify SDK: the app reports that limitation. SpotDesk's own HTTP requests, such as artwork and update checks, use its proxy configuration.

## What playback cannot do

- Play offline, download tracks for later, or remove ads.
- Bypass an account's entitlements or Spotify's copy protection.
- Guarantee lossless delivery from a quality setting alone.
- Play local audio files, including Spotify's Local Files playlist.
- Join a Jam directly through SpotDesk; use Spotify’s own app.
- Override a Jam host’s permissions. Queue and playback controls follow the permissions Spotify reports.

Platform limits are listed in [The SpotCore backend](spotcore.md#platforms).
