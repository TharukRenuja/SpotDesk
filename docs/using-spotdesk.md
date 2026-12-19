---
title: Using SpotDesk
description: Browse your library, manage playlists and use the player.
nav_order: 2
---

# Using SpotDesk

A tour of the window and the things you can do with it.

See the [Everyday use reference](everyday-use-reference.md) for detailed controls, accessibility and command-line usage.

## The window

SpotDesk has three permanent areas:

- **Sidebar** on the left: Home, Search and your library. Collapse it with **Ctrl+B** (**Cmd+B** on macOS).
- **Top bar**: back and forward, search, the account menu, and Settings. It also shows background work such as a library refresh or a rate-limit wait.
- **Player bar** along the bottom: cover, song details, transport controls, the device picker and the queue button.

The rest of the window shows the current page. **Alt+Left** and **Alt+Right** move through your page history.

## Home

Home gathers what Spotify recommends for the account. Shelves appear as their data arrives, and any shelf that fails keeps the cards already on screen.

- **Made for you**: personalized playlist cards in Spotify's order.
- **Your top mixes**: artist, genre and decade mixes.
- **New releases**: new albums, EPs and singles from artists you follow.
- **Recently played** and **Your podcasts**.
- **Recommended for you**: songs picked from what you play.

Open **Stats** to see your top artists and songs.

Cards open their playlist, album or artist page. The play button on a card starts it.

## Library

The sidebar shows your saved playlists, albums, artists, podcasts and audiobooks together. **Select a category** to narrow the list. Select it again to see everything.

| To do this | Use |
| --- | --- |
| Find something you've saved | **Search in Your Library** filters the current list. |
| Change the order | Each category has its own sort options. **Playlists** also offers manual ordering and the **By You** filter. |
| Make more room for the main view | Collapse the sidebar into the **cover rail**. It keeps your filter and shows playlist folders in the mixed view. |

Click a playlist or album to open it. Right-click one for its menu: play, edit details on a playlist you own, share, move a playlist into a folder, or remove it from the library.

### Playlist folders

Choose **Folder** from the library’s add menu to create one. Use **Move to folder** on a playlist to put it inside.

- **Sidebar** — Expand and collapse folders to see playlists inline.
- **Cover rail or expanded Library** — Open a folder to browse it. Use **Back** to go up one level or **Your Library** to return to the root. Search includes subfolders, and returning restores your search and scroll position.

## Search

The search field in the top bar searches Spotify's catalogue. Results open with a **Top result** card, then grouped sections for songs, artists, albums, playlists, podcasts and episodes. The filter chips above the results switch between **All** and a single kind. **Show more** loads the rest of a section.

Press **Ctrl+F** (**Cmd+F**) or **/** to focus search from anywhere.

## Pages

### Playlists

A playlist page shows its cover, name, description, owner and songs. Use **Play** to start from the first available song in the current order, or double-click a row to start there.

Playlist editing:

- **Edit details** changes the name, description, cover and public setting.
- Drag rows to reorder them, or select several and use the row menu.
- **Delete** removes a playlist you own, recoverable from Spotify for 90 days. For someone else's playlist it only removes it from your library.
- **Go to playlist radio** starts a radio based on the playlist.

### Albums, artists and shows

Album pages list the track list and let you save the album or queue it whole. Artist pages show popular tracks, albums, singles and related artists. Show pages list episodes, with played state and release dates. Audiobook chapters appear in the same view as episodes.

### Profiles

Click the account avatar, then your name, to open your profile. It shows your public playlists, top artists and top tracks, and the profiles you follow. **Edit profile** changes the display name and photo. Other people's profiles can be followed or reported from the same page.

### Radio

A song, playlist, album or artist can open a Spotify radio seeded by it. The radio is a normal collection, so it can be played, queued and filtered.

## The queue

The queue panel has two parts: **Playing next** holds the songs you queued yourself, and **Next up** holds what follows in the current playlist, album or radio. **Playing from** names the source.

Main actions:

- **Add to queue** appends a song after the ones you queued.
- **Play next** puts it at the front of **Playing next**.
- Drag rows to reorder them, and right-click to remove one.
- **Clear queue** removes upcoming tracks while keeping the current song. Some devices or shared sessions may not allow it.

Queue editing follows the device that is playing. If an action is disabled, let the queue finish updating and check that you have permission to control that device.

## Lyrics

The lyrics panel follows the playing song when Spotify has synchronized lyrics. Press **L** to toggle it and **F** for full screen. **Esc** leaves full screen. A song without lyrics shows **No lyrics** rather than a guessed version. During an ad, the panel shows **Advertisement**.

## Accounts

The account menu lists saved accounts, the active one first. From there you can:

- Switch account. Playback does not start or move automatically.
- **Add account** to sign in to another Spotify account.
- Edit a saved account's player. Each account keeps its own [playback choice](playback.md#choosing-a-player); Native is a Premium option.
- Sign out or remove a saved account.

## Jam

On eligible Premium accounts, start a Jam from the queue panel. **Invite** copies a link or shows a QR code, participants appear with their avatars, and **End** closes your session.

You can also join a Jam directly in SpotDesk. Open a Jam invitation, choose **On SpotDesk** or **On Host’s Device**, then select **Join Jam**. Listening on SpotDesk requires Premium. As a guest, the controls available to you follow the host's permissions.

## Listening activity

**Listening activity** in the account menu shows what the people you follow are playing. What appears depends on what Spotify shares, and activity may take time to update.

## Mini player

Press **Ctrl+M** (**Cmd+Shift+M** on macOS), use the shrink button, or choose **Switch to it** in Settings. The mini player stays compact. Its legacy skin support is kept for backward compatibility with Spotifast; themes are the recommended way to customise SpotDesk. See [Appearance](appearance.md#mini-player-skins).

## Keyboard shortcuts

The full list is in **Keyboard shortcuts** in the account menu, or press **?** (or **Ctrl+/**).

| Key | Action |
| --- | --- |
| `Space` | Play or pause |
| `Ctrl+Left` / `Ctrl+Right` | Previous or next song |
| `Shift+Left` / `Shift+Right` | Seek 10 seconds |
| `Ctrl+Up` / `Ctrl+Down` | Volume up or down |
| `M` | Mute or unmute |
| `B` | Like or unlike the playing song |
| `S` | Toggle shuffle |
| `R` | Cycle repeat |
| `Q` | Show the queue |
| `L` | Show the lyrics |
| `F` | Full screen lyrics |
| `Ctrl+F` or `/` | Search |
| `Ctrl+B` | Show or hide the sidebar |
| `Alt+Left` / `Alt+Right` | Back or forward |
| `Ctrl+H` | Home |
| `Ctrl+L` | Liked Songs |
| `Ctrl+M` | Mini player |
| `Ctrl+,` | Settings |
| `Ctrl+W` | Close the window |
| `Ctrl+Q` | Quit |

On macOS, use **Cmd** in place of **Ctrl**, except for **Home**, which is **Cmd+Shift+H**, and the mini player, which is **Cmd+Shift+M**. The dialog lists every shortcut, including the selection and playlist keys.

## Notifications and errors

Errors appear as a short message above the player bar, and persistent problems stay in a banner until dismissed. The top bar shows a spinner while a background request is waiting, including when Spotify asks the app to slow down.
