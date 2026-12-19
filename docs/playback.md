---
title: Playing music
description: Choose a player, connect a device and adjust playback for your Spotify account.
nav_order: 3
---

# Playing music

Choose where to listen, control what plays next and adjust the options your account supports.

## Account support

| Feature | Free | Premium |
| --- | --- | --- |
| **Web playback** | Yes, with Spotify ads | Yes |
| **Native playback** | — | With a personal Soloist key and a supported computer |
| **Spotify Connect** | Available devices and controls depend on Spotify | Available devices and controls depend on Spotify |
| **Join a Jam** | On the host's device | On SpotDesk or on the host's device |
| **Host a Jam** | — | Available to eligible accounts |

Jam controls follow the host's permissions. Spotify also decides which content is available to your account and region.

## Choosing a player

| Option | Best to know before choosing |
| --- | --- |
| **Web** | Works with Free and Premium accounts. Needs a compatible browser installed on your computer. |
| **Native** | A Premium option that uses Spotify's own Soloist player. Requires a personal Soloist key and a supported computer. |

Free accounts connect through Web automatically during setup. Premium accounts can select either option and press **Connect Web** or **Connect Native**.

### Web playback

SpotDesk uses an installed browser to play Spotify music. That browser needs to support Spotify's protected playback. SpotDesk does not include a browser of its own.

If SpotDesk finds a browser but cannot play music through it, follow [Web playback help](troubleshooting.md#web-playback-will-not-connect). There is also an optional Qt helper for advanced installations; it is not required if a compatible browser works.

### Native playback

Native uses Spotify's own player, downloaded during setup. It needs Spotify Premium and a personal Soloist key. The key instructions are linked from the Native setup screen and in [Spotify's Soloist documentation](https://developer.spotify.com/documentation/soloist). If you do not have a key, choose Web instead.

Keep Spotify's mobile or desktop app open on the same account and network during the first connection. When **SpotDesk** appears in Spotify's device picker, select it and leave Spotify open until setup finishes.

Native is available on supported Linux systems, Windows x86_64 and Apple Silicon Macs. Intel Macs use Web. SpotDesk only recommends Native when it is supported on your computer.

### Change your choice later

Open the account menu, edit the account's playback choice and select a player. **Engine** in the account settings means Web playback. Each saved account keeps its own choice.

## Listen on another device

Open the device picker in the player bar and select your phone, speaker or another available Spotify device. If the device is missing, open Spotify on it with the same account and try again.

The controls follow the device that is playing. Some devices or accounts do not allow every action, so unavailable controls may be disabled.

## Everyday controls

Use the player bar to play, pause, skip, seek, shuffle, repeat and adjust volume. Your keyboard's media keys also work.

For podcasts and audiobook chapters, the player shows speed controls and **−15** / **+15** second buttons when the content and device support them.

Closing the window keeps music playing by default. To change this, open **Settings → General** and turn off **Keep playing when closed**. Use **Quit** from the tray or menu-bar icon to close SpotDesk completely.

## Quality and equalizer

Open **Settings → Playback & Storage** to see the quality choices available to your account and player. SpotDesk waits for Spotify to confirm a change before saving it.

Supported Premium Native players also offer an equalizer here. Choose a preset or adjust the bands yourself. The equalizer drawn by an old mini-player skin is separate and does not control the Native player's sound.

A quality selection is a preference, not a guarantee of the format Spotify delivers. The mini player shows a reported bitrate when available, or an estimate for the confirmed quality setting. Unavailable bitrate and sample-rate values show dashes; hover them for an explanation.

## Spotify Connect and Autoplay

This computer appears as **SpotDesk** in Spotify Connect.

**Autoplay** lets SpotDesk continue with similar music when a list it started finishes. It does not change another device's own autoplay preferences.

## A few limits

SpotDesk needs an internet connection. It does not download songs for offline listening, play local audio files or remove ads. Music and audiobooks remain subject to your Spotify account and region.

You can host or join a Jam directly in SpotDesk where Spotify allows it. Open a Jam invitation, choose where to listen and select **Join Jam**. Listening **On SpotDesk** requires Premium; **On Host’s Device** lets you join on the host's device. Available controls follow the host's permissions.

If music will not start or a connection keeps failing, use [playback troubleshooting](troubleshooting.md#playback-does-not-start).
