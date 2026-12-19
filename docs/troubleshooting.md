---
title: Fix a problem
description: Fix sign-in, playback, installation and update problems.
nav_order: 5
---

# Fix a problem

Find the closest description below and try its steps. If the problem continues, [report it](https://github.com/TharukRenuja/SpotDesk/issues/new/choose) with the message SpotDesk shows.

## My computer blocks the app

The beta's Windows builds are unsigned, and its macOS builds are not notarized. Your system may warn you when opening them.

First, check that you downloaded SpotDesk from the [official releases page](https://github.com/TharukRenuja/SpotDesk/releases). On Windows, a SmartScreen prompt may offer **More info → Run anyway**. On macOS, after trying to open the app, check **System Settings → Privacy & Security** for an **Open Anyway** option. Your computer's policies may prevent these options; on a managed computer, ask its administrator.

## Sign-in does not finish

1. Check your internet connection, close the sign-in window and try **Sign in with Spotify** again.
2. Finish signing in on Spotify's page, then give SpotDesk time to verify and save the account.
3. If SpotDesk shows a saving or credential-store error, unlock your computer's password store or keyring and retry.

If the sign-in window never opens, expand **Technical details** if offered and include the message in a report. Do not install browser helpers from an unknown source.

If you are using **Enter cookies instead**, an expired cookie will fail. Copy a fresh session cookie using the instructions beside that option, or use the normal Spotify sign-in. Never post a cookie in a bug report.

For an account that needs you to sign in again, use its sign-in button. **Add account** lets you sign in to a different account. Closing an Add account attempt keeps your existing account signed in.

## Playback does not start

Check the device picker first: music may be playing on your phone or speaker. Choose the device you want, then try a song that plays in Spotify's own app with the same account.

If no device plays the song, it may be unavailable for your account or region. If the problem affects only SpotDesk, follow the instructions for your playback choice below.

### Web playback will not connect

1. Check that a compatible browser is installed and can play Spotify's Web Player.
2. If you use Brave, enable **Widevine** in its settings and let it finish installing. Widevine is the browser component Spotify uses for protected music.
3. Return to SpotDesk and retry the connection.

Finding a browser does not always mean it is ready to play protected music. If SpotDesk still cannot connect, expand **Technical details** and include those details in a report. You do not need to interpret the list of rejected browser candidates yourself.

### Native setup times out

1. Confirm that the account has Spotify Premium and a valid personal Soloist key.
2. Open Spotify on your phone or desktop using the same account and network.
3. Select **SpotDesk** in Spotify's device picker when it appears, and keep Spotify open until setup finishes.

SpotDesk retries timeouts quietly before showing a failure. If it still cannot connect, choose **Try again**, check the key or choose Web playback instead. Closing or cancelling the connection attempt keeps the account signed in.

If the last setup screen says playback disconnected, use **Reconnect playback** before finishing.

### Audio key refused

If SpotDesk says Spotify refused an audio key, Spotify has not allowed that player to play the song. Clearing the cache or changing quality will not fix that decision.

Wait and try again, switch between Native and Web where available, or use another Spotify device. If Spotify's own app also fails, check the account and song there first.

## Spotify asks the app to slow down

This means Spotify is temporarily limiting requests. Some pages may take longer to load; the spinner in the top bar explains what is waiting when you hover it.

Wait a little and let SpotDesk retry. Signing out, clearing caches or reinstalling does not remove Spotify's limit. If it keeps happening for hours, include the time and the message in a report.

## My theme, font or skin does not look right

- **A font is unavailable:** install that font on this computer, or choose **SpotDesk** in the font picker to return to the bundled font.
- **A theme will not load:** switch back to **SpotDesk**. If you edited the theme yourself, use the [theme guide](_reference/theme-system.md#reloading-and-troubleshooting) to check the file.
- **Part of a skin is missing:** try another skin. Older skins may be incomplete; SpotDesk uses its default artwork for missing pieces where possible.
- **A skin's EQ or visualizer does nothing:** those old panels do not control Native audio. Use the supported equalizer under **Settings → Playback & Storage**. The standard beta does not include audio visualizers or MilkDrop.

## The welcome-screen background stays still

A still image is expected while the video loads, when **Reduce motion** is enabled, or while the window is unfocused. Click back into the window and check the motion setting if you want animation.

If the background cannot load, SpotDesk remains usable with its fallback background. You do not need to install a separate video player or conversion tool. Include the log if the problem persists.

## I cannot update

Open **Settings → Updates & About** and select **Check for updates**. To find builds marked as pre-releases on GitHub, visit the [releases page](https://github.com/TharukRenuja/SpotDesk/releases).

| What you see | What to do |
| --- | --- |
| **Download update** | Download the update. When SpotDesk shows **Ready to install**, choose **Restart to update** when you're ready. |
| **Download from GitHub** | Follow the installation-specific message in the dialog. If you installed SpotDesk from a package downloaded on GitHub, use the button to find the corresponding newer package. |
| **Retry download** | Check that your computer can reach GitHub, then retry. |

If verification fails, download a fresh build from the project's releases page and [report the error](#reporting-a-bug).

## Reporting a bug

Include:

- Your SpotDesk version from **Settings → Updates & About**.
- Your operating system and whether you chose Web or Native playback.
- What you were trying to do, what happened and the steps to repeat it.
- The error text or a screenshot, with private information hidden.
- The last run's `spotdesk.log`, and `panic.log` if the app crashed, when available.

[Open a bug report](https://github.com/TharukRenuja/SpotDesk/issues/new/choose) in the SpotDesk repository. You do not need to decide which library caused the problem.

### Finding logs

| Computer | Log folder |
| --- | --- |
| Linux | `~/.local/state/spotdesk/` |
| macOS | `~/Library/Application Support/SpotDesk/` |
| Windows | `%LOCALAPPDATA%\SpotDesk\data\` |
| Windows portable copy | The `state` folder inside `spotdesk-data`, beside the app |

Read logs before sharing them and remove anything private. If you use custom locations or a migration failed, the startup log records the paths in use. [File locations](_reference/settings-and-files.md#where-things-live) has the advanced details.
