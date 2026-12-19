---
title: Everyday use reference
description: Detailed controls for library views, playback, desktop integration and the command line.
nav_order: 9
---

# Everyday use reference

Look up a specific control or workflow. Start with [Using SpotDesk](using-spotdesk.md) for a tour of the app.

[Library and search](#library-and-search) · [Playlists and discovery](#playlists-and-discovery) · [Playback and lyrics](#playback-and-lyrics) · [Settings and desktop integration](#settings-and-desktop-integration) · [Keyboard, accessibility and commands](#keyboard-accessibility-and-commands)

## Library and search

### Library sizes

| View | How to use it |
| --- | --- |
| **Sidebar** | Browse saved items as a list or grid. Select a category to filter, then select it again to return to the mixed view. |
| **Cover rail** | Select the Library icon or press **Ctrl+B** (**Cmd+B** on macOS). Hover over artwork for names and right-click for item actions. |
| **Expanded Library** | Select **Expand Your Library** for a full card grid with its own search, sort and filter controls. Choose **Restore** to return to the previous page and sidebar width. |

Open **Search in Your Library** to narrow the current list. **Escape** closes the search field and keeps the query. The highlighted search icon shows that the list is still filtered.

Expanded Library starts with all available categories. Its category and creator filters are independent of the regular sidebar. With **Playlists** selected, use **By You** or **By Spotify** to narrow the view. Changing the expanded view leaves your saved sidebar width and list/grid preference intact. **Reduce motion** skips panel transitions.

### Library order

Select **By You** under Playlists to show only playlists owned by your signed-in account, alongside Liked Songs. Followed playlists and collaborative playlists owned by someone else are hidden, including pinned ones. The selected sort still applies. The normal sidebar keeps its expandable folder tree.

In the artwork rail and expanded Library, opening a folder shows its contents and search includes subfolders. With By You enabled, empty folders are hidden and counts show your playlists. Turn By You off to restore the full list. The choice is remembered on this computer and only affects the Playlists shelf.

It uses the ownership information already loaded with your library and makes no additional Spotify requests.

The menu below the Library filters selects an order for each section. **Alphabetical** and **Recently played** are available throughout. Albums and podcasts also offer **Recently added**, using their actual save dates. Spotify does not supply equivalent dates for followed playlists or artists, so those sections do not offer that choice. Entries with missing save dates come last.

**Alphabetical** keeps your Spotify playlist folders, as Spotify does: playlists sort by name inside each folder, and folders sort by name among the playlists beside them. A search still lists matching playlists flat.

**Spotify custom order** follows your playlist order and folders from Spotify. Set up playback on this computer to load that order. Your playlists stay visible while it loads, and SpotDesk remembers the last order for your account. When you rearrange your library in another Spotify app, SpotDesk picks up the new order when you switch back to it.

Items you pin in SpotDesk remain at the top, including items from a closed folder. Sorting or dragging Library items changes their order only in SpotDesk; it does not rearrange your Spotify library.

Drag playlists to choose **Local custom order**. New playlists appear below the pinned group. Selecting **Alphabetical**, **Recently played** or **Spotify custom order** keeps the saved arrangement, so selecting **Local custom order** restores it. The playlist context menu's **Sort by recently played** also preserves it.

Upgrading keeps the previous default: a saved local playlist arrangement wins; otherwise available Spotify folders keep their order, and a flat playlist list uses recent plays. Other sections keep their supplied Library order until you select a sort. Choosing a sort loads the rest of that Library section in the background. If loading fails, choose the order again to retry.

Liked Songs starts pinned at the top. Drag it between pins to choose its position, or below the pin block to unpin it and put it in **Local custom order**. Other pins can sit above it. Its right-click menu also offers **Unpin** and **Pin to top**; pinning adds it after your existing pins. The arrangement survives restarting SpotDesk and switching sort choices.

When unpinned, Liked Songs follows **Alphabetical** or **Recently played** like the other rows. In **Spotify custom order**, it appears after the playlists because it has no place in Spotify's playlist tree. Returning to **Local custom order** restores its saved position. Dragging a song onto Liked Songs still saves that song, wherever the row sits.

Experimental audio visualizers and MilkDrop are not available in the standard SpotDesk beta. Their inherited skin panels and saved appearance preferences do not mean that Spotify audio is captured or passed through an in-process EQ. Use the supported Native receiver equalizer under Settings > Playback & Storage.

With **Reduce motion**, appearance changes take effect immediately and the welcome screen uses a still image. See [Layout and motion](appearance.md#layout-and-motion).

In **Settings > General > Language and library**, **Compact track list** puts each song on one line. In narrow lists, the added date follows the artist credits with a spaced bullet; each artist name remains a separate link.

### Scrolling shelves

The tiles at the top of Home show what you played most recently, as Spotify's Home does: the playlists, albums, artists and podcasts you played from, Liked Songs, and songs you played on their own, newest first. A tile opens its page, and its play button starts it again; a song's tile plays the song and opens its album.

Until Spotify's play history arrives, or when it holds fewer than eight, Liked Songs and the first playlists in your Library fill the rest.

**Made for you** shows the personalized playlist cards Spotify returns for your account, in Spotify's order, when local playback and a current Web API Home grant for that playback account are available.

If local playback is unavailable, the session read fails, or the grant check fails, the same shelf shows approximate matches found through a Web API playlist search, which can be rate-limited. If a refresh fails, cards already on screen remain available; **Retry** is shown when the first load fails.

Spotify DJ is left out because SpotDesk cannot play its special context.

**Your top mixes** follows Made for you with the artist, genre and decade mixes Spotify builds from your listening, in Spotify's order. It comes from the same personalized read and has no fallback: the shelf appears once local playback has read it, and stays hidden for accounts Spotify gives no top mixes. If a refresh fails, the mixes already on screen remain.

**New releases** shows the latest albums, EPs and singles from the artists you follow, newest first. A card opens its release. The shelf's title opens the **New releases** page, which lists every song of those releases, newest release first, with Play and Shuffle as on a playlist.

The releases come from the feed behind the bell in Spotify's own apps when local playback is set up; reading it there does not mark anything as seen in Spotify. Without local playback, or when that feed cannot be read, the shelf asks the Web API for the newest albums and singles of up to 50 of the artists you follow instead.

The shelf stays hidden when there are no releases.

In Discover Weekly and Spotify's other playlists, a song's menu offers **Hide in this playlist**, as Spotify's apps do. A hidden song stays in the list, greyed out, and is skipped when the playlist plays; **Show in this playlist** brings it back. Spotify keeps the choice, so it carries over to its other apps. This needs local playback.

Point at a horizontal shelf, such as Made for you or Recently played on Home, and hold `Shift` while turning the mouse wheel. The shelf moves while the surrounding page stays put. Release `Shift` to scroll the page normally.

### Podcasts on Home

Home has a **Your podcasts** shelf below Recently played. It lists episodes you have started and not finished, with the time left, followed by each podcast's newest episode if it came out in the last 30 days and you have not started it, marked **New**. It covers the eight podcasts you saved most recently and the five newest episodes of each.

Audiobooks are left out. The shelf is hidden when there is nothing to show. Click a card to open the podcast, or use its play button to play the episode. An episode you have started continues from where you left it. The same is true of Play on a podcast page, a saved episode, or a search result.

### Collection toolbar

Liked Songs keeps Play, Shuffle, Search and Sort, without a three-dot menu. Other music collections have Radio and Share icons beside their existing save/follow control. Share copies the collection link directly. Podcast and audiobook pages offer Share without a Radio shortcut.

Owned playlists keep a three-dot menu containing Edit details, Go to playlist radio, Share, and Delete. Play, shuffle and library membership stay on the existing toolbar controls. These headers do not include a Refresh action.

### Viewing cover artwork

Click the cover at the top of a playlist, album, artist, or podcast page to see it enlarged, at the largest size Spotify has. Click anywhere or press `Esc` to return to the page.

### Links in playlist descriptions

Links in a playlist's description stand out from the rest of it and can be clicked: a link to a Spotify playlist, artist or other page opens it here, and a web link opens in your browser.

### Release dates

Hover over the year at the top of an album, single or EP page to see its full release date, like "Oct 5, 2026". Spotify knows some releases only to the year, for those, hovering will just show the year.

### Discovering music

Open Search without a query to see recent searches above Spotify’s Browse all cards. Recent searches stay in one row; use the arrow buttons or scroll sideways to reach older queries. Click a query to search again, or its remove button to forget it. Category cards open Spotify shelves that wrap to fit the content panel.

Use the top Back and Forward buttons to navigate categories and return to Search. Discovery loads on demand through SpotCore and does not delay startup. A discovery request that takes longer than 30 seconds shows an error with Retry rather than leaving the loading indicator running.

### Playing a song from search

A song picked from the search results plays on its own, and, with Autoplay on, Spotify continues with songs it suggests after it, as in the Spotify apps. The other results are not queued after it.

### Opening a Spotify link

Paste a link to a song, album, artist, playlist or podcast into the search box and press `Enter` to open it. A link to a song opens its album with the song selected and in view. SpotDesk does not start playing it.

### Search from a launcher

A Spotify search link opens Search and fills the box. To open it from a launcher or keyboard shortcut, run:

```sh
spotdesk 'https://open.spotify.com/search/here%20comes%20the%20sun'
```

This starts the app if needed or opens its existing window. When signed out, the latest search link waits for sign-in. Use `https://open.spotify.com/search` without a query to open an empty, focused search box.

On Linux, `playerctl --player=spotdesk open` accepts the same search link when the app is running. Links to songs, albums, and playlists still start playback as before.

## Playlists and discovery

### Dragging beyond the visible list

Hold a dragged song near the top or bottom of an editable playlist's visible area to scroll. Scrolling gets faster closer to the edge and stops when you move away or release the mouse. This lets you move a song from the end to the beginning without dropping it along the way. Clear filters and sorting before reordering playlist songs.

Drag a song from the player bar, the queue, or another list into an open editable playlist. The line between rows marks its insertion position. Dropping below the last row appends; the blank area of an empty playlist accepts its first song. The source song stays in its list or queue, and playback continues unchanged. Dragging a row within the same playlist still moves that row.

Select several songs with `Ctrl`-click (`Cmd`-click on macOS) or `Shift`-click, then drag any selected row. The whole selection travels together in its displayed order, even if you selected the rows in a different order. The preview names the first song and counts the rest.

Drop it on a sidebar playlist to append, between rows of another editable playlist to insert, or on Liked Songs to save every selected song. Selected rows have a translucent neutral highlight. Keyboard focus uses the row highlight without an extra outline.

Dragging an unselected row copies just that song. Reordering within a playlist still moves one song at a time. Several selected songs dropped back between the rows of their own open playlist stay where they are. Dropped on that playlist in the sidebar, they ask before being added again.

### Copying and pasting songs

Press `Ctrl+A` (`Cmd+A` on macOS) in a playlist, album or Liked Songs to select every song the list shows. A filter narrows the selection to the matching songs. In a long playlist that is still loading, it selects the songs loaded so far.

`Ctrl+C` (`Cmd+C`) copies the selected songs' `open.spotify.com` links, one per line, ready to paste into another playlist, a message, or Spotify's own apps. `Ctrl+V` (`Cmd+V`) in a playlist you can edit adds every song link on the clipboard to its end.

Links copied from SpotDesk add their rows at once; links from elsewhere appear as soon as Spotify names the songs. Songs already in the playlist ask before being added twice, and links that are not songs, such as albums, are skipped.

`Ctrl+X` (`Cmd+X`) in a playlist you can edit copies the selected songs' links the same way and removes the songs from the playlist, so `Ctrl+V` in another playlist moves them there.

These keys edit the text instead while a search, filter or other text field has focus.

To copy a song's title or artists instead of its link, right-click it and open **Copy details**. It offers the song title, the artists, or both as "Artist - Title".

Clear any playlist filter or sort before placing songs between rows, so the visible positions match Spotify's order. A duplicate confirmation keeps the chosen position when you select **Add anyway**. Dragging near the top or bottom of the playlist scrolls to positions beyond the visible rows.

The Library sidebar also scrolls near its edges when you drag a song toward a playlist or reorder its entries. Only the list under the pointer scrolls.

### Episode playlists and menus

Playlists containing only episodes show episode cards with their show, description, release date, duration and progress. They count episodes rather than songs and have no Album column or shuffle button. Click the show name to open its page. Missing duration is shown as unavailable rather than zero.

Episode menus offer Add to playlist, Save to Your Episodes (or Remove from Your Episodes when saved), Add to queue, See Episode Description, and Share. The description opens inside the app without starting playback. Editable playlists retain their context-specific removal actions.

### Song context menus

Right-click a song for Add to playlist, its Liked Songs action, then Add to queue. Context-specific removal and navigation actions follow. Add to queue appends after songs already queued manually; the menu has no separate Play next entry. Share contains Copy link and Copy details. Open Copy details to choose Song title, Artist, or Artist and song title.

Collection menus also group Copy link under Share. These menus do not offer Open in Spotify. Child menus use compact widths and open beside their parent, with less width when space near the window edge is limited.

### Recent

| View | What it shows |
| --- | --- |
| **Recent** in the queue panel | Recent listening with quick access to individual tracks. |
| **Recents** under **History & Stats** | Spotify listening history grouped by date and source. Consecutive standalone songs can appear in one expandable entry. |

Open a group to see its songs. More history loads as you scroll. If Spotify reports more plays than are loaded, the group count can be higher than the number of rows currently shown.

### Friends Activity

The people button in the player bar, beside Queue and Lyrics, opens what the people you follow on Spotify are listening to. It takes the place of the Queue or Lyrics panel on the right, and they take its place in turn. While it is open it refreshes every 15 seconds.

A blue dot on the avatar and bars in place of the time mean the person is listening right now. Pointing at an avatar shows a play button: click it to play their song, or to pause it when that song is already playing here. The song's title opens its album, the artist opens their page, and the line below opens the playlist, album or artist it plays from.

The panel needs playback on this computer, since only that session can read it. In a very narrow window the people button gives way so the playback controls keep their room; widen the window to bring it back.

### Radio

**Go to song radio** in a song's menu opens a page of songs Spotify picks to go with it, without starting playback. Playlist, album, and artist menus have **Go to playlist radio**, **Go to album radio**, and **Go to artist radio**.

A song radio starts its list with the song it is based on, once, followed by the rest of Spotify's mix in its order. Shuffle still decides what plays first. If Spotify will not provide the seed song, the radio leaves it out.

Spotify mixes a radio afresh each time it is asked, so the page keeps the songs it shows: **Play**, **Shuffle**, and a double-clicked row play those songs, and the queue names the radio. **Save as playlist** creates a private playlist named after the radio with the songs on the page.

Radio comes from Spotify's playback service, so it needs playback on this computer to be set up; the page can then play on any device.

### Play counts

Album pages have a **Plays** column, and an artist's popular songs show how often each was played, as Spotify counts them. The counts come from Spotify's playback service, so they need playback on this computer to be set up. Without it, or when Spotify does not answer, the lists leave the counts out. The column needs a window wide enough for it.

Click the **Plays** heading to sort the album's songs from most to least played, again for least to most, and a third time to return to album order. Songs without a count sort last.

The same answer gives an artist's monthly listeners, which the top of the artist page then shows first.

### Discography

Use the artist page’s filters to browse **Albums**, **Singles & EPs**, **Compilations**, or **Appears On**. Choose **Show all** to open the full discography with those filters.

On listener profiles, **Show all** opens the full **Public playlists**, **Followers**, or **Following** section. In **Following**, switch between **All**, **Artists**, and **Profiles**.

### Upcoming albums

Artist pages show a **Release countdown** section between Popular and Discography when Spotify supplies a countdown page. Select its album row to open the artwork, countdown, track preview and Pre-save button. The preview shows play counts when Spotify supplies them and the window has room for the extra column.

Discovery needs both a ready same-account Spotify access (local playback) connection and a verified Web API sign-in, including when Soloist handles playback. Until both are ready, a fresh artist visit may show no countdown card. Visiting the artist never pre-saves an album. Cards disappear after release time.

Open a `spotify:prerelease:` URI or an `open.spotify.com/prerelease/` link with SpotDesk to see the artwork, release countdown and track-list preview. This requires local playback authorization. Pre-save adds the resolved album to your Spotify library and confirms its saved state. Unavailable preview tracks cannot start playback.

The browser's **Open in app** action uses the registered `spotify:` handler. Pasting an HTTPS address into the browser opens Spotify's website; SpotDesk does not take over HTTP or HTTPS associations.

### Playlist covers

Open a playlist you own and choose **Edit details → Change cover**. Select a JPEG or PNG, check the preview, then choose **Upload cover**. Cancelling the picker leaves your previous selection intact. An upload error keeps the preview so you can try again.

Uploading the cover is separate from **Save**, which saves the playlist name, description, and visibility. Spotify doesn't let apps remove a description, so clearing the field keeps the current one. You can replace it with other text instead.

If Spotify refuses permission, sign in again and approve image uploads. If you use your own Client ID, authorize it again in Settings as well.

## Playback and lyrics

### Beta playback and settings

See [Playback](playback.md) for quality, receiver EQ and supported controls, [Appearance](appearance.md) for installed fonts and skins, and [Privacy](privacy.md) for current storage paths and settings migration. The mini player derives its bitrate display from reported audio information or the confirmed quality preset.

Legacy `bitrate` and decoder/output fields no longer configure playback and are omitted when settings are saved.

### Starting a playlist and resuming

| To do this | Use |
| --- | --- |
| **Start a collection** | Choose **Play** to start from the first available row in order, or from a shuffled starting point when Shuffle is enabled. Double-click to start at a specific occurrence. |
| **Play a filtered or sorted list** | Choose **Play** or double-click a row. Upcoming tracks follow the rows shown. Sorting leaves the saved playlist order intact. |
| **Resume a paused song** | Press **Space** or use **Play** in the player bar. |
| **Choose what plays next** | **Play next** inserts the selected songs before your existing manual queue. **Add to queue** appends them. Device and Jam permissions determine which actions are available. |

A view with no playable songs disables **Play**. Move and drag-to-reorder actions are available in the playlist’s original order. You can still remove an editable playlist row from a sorted or filtered view. See the [Queue contract](queue.md) for details.

### Playing from the sidebar

Double-click a playlist, Liked Songs, album, artist, or podcast row in the Library sidebar to start playing it. A single click still opens the row's page. Pointing at a row's cover art also shows a play button, but only when the sidebar is not in compact mode.

At narrow window sizes, track lists hide Date added when its column does not fit. The date stays out of the artist subtitle; widen the content panel to see it.

### Shuffle modes

For music, the shuffle button cycles Off, Shuffle, Smart Shuffle, then Off when Spotify reports Smart Shuffle available for the current context. Unsupported contexts cycle between Off and Shuffle. Both the player bar and the playing collection's shuffle button use the same cycle.

### Where the music is playing from

Look for **Playing from** above the current song in the queue panel. It names the playlist, album, artist, radio, or other playback source when available. Select the name to open its page.

### When Spotify won't play a song here

If a song shows up as playing but nothing plays, and a banner says Spotify won't let this computer play this song right now, see [Spotify refused the audio key](troubleshooting.md#audio-key-refused).

### Jam sessions

Start a Jam on an eligible Premium account from the queue panel. **Invite** shares a link or QR code. When joining, choose **On SpotDesk** to listen locally with Premium, or **On Host’s Device** to join the host’s playback.

Guests can use the queue and playback controls the host allows. If the connection drops while you’re outside a Jam, background discovery failures stay quiet. See [Jam controls](using-spotdesk.md#jam).

### Choosing the audio output

Playback uses the output selected by your operating system and playback engine. Use your system sound settings to choose speakers, headphones or another output. The Spotify Connect picker switches between Spotify playback devices, rather than this computer's hardware audio outputs. Older saved `audio_device` preferences remain readable but are not applied.

### Sleep while playing

While music plays on this computer, SpotDesk keeps it from going to sleep on its own, so a long playlist is not cut off by the idle timer. The display still turns off and the screen still locks as usual, and you can still put the computer to sleep yourself or close the lid. Pausing or stopping, or playing on another device, lets the computer sleep again.

On Linux this asks the desktop (through the desktop portal, or else systemd-logind), so it depends on the desktop honouring the request; GNOME and KDE do.

### Google Cast playback

Use the [device picker](playback.md#listen-on-another-device) to look for available speakers and speaker groups. Available outputs and controls depend on your current playback connection and what Spotify reports.

### Lyrics

Select the microphone in the player bar or press **L** to open lyrics. Spotify supplies the lyrics when they’re available. Synced lyrics highlight and follow the active line.

| To do this | Use |
| --- | --- |
| **Pause following** | Scroll the lyrics. |
| **Resume following** | Select **Follow**. |
| **Jump within a song** | Select a timed line. |
| **Open fullscreen** | Select the expand control or press **F** while no text field has focus. Press **F** or **Esc** to leave fullscreen. |
| **Change the highlight colour** | Open **Settings → Appearance → Fullscreen lyrics**. |

Wide fullscreen views can show artwork beside the lyrics. For instrumentals or when lyrics are unavailable, the artwork fills the view.

![Fullscreen lyrics with album artwork](assets/images/gallery/lyrics.webp)

## Settings and desktop integration

### Finding a setting

The Settings page has its own search field under the title. Type to narrow the page to matching rows; sections without matches disappear. Clear the field to see everything again.

### Middle-click autoscroll

With **Middle-click autoscroll** enabled, click the middle button over a scrolling list and move the pointer away from that point. That list follows the pointer, faster as the distance grows, and the pointer shows the direction it is scrolling. Speed and dead zone match Chromium's autoscroll.

Moving across another pane keeps the original list in control. A small dead zone prevents an ordinary middle-click from moving the view. You can also hold the middle button while moving and release it to stop. Otherwise click again, press Esc, turn the wheel, or switch to another window to stop.

Text fields keep middle-click paste, and sliders and scroll bars keep their own dragging.

**Middle-click autoscroll** is on by default on Windows. On Linux, use Settings search to find and enable it. The Linux default leaves middle-click available for primary-selection paste.

### Updates

Open **Settings → Updates & About → Check for updates**. You can also select the update badge when one appears in the top bar.

| What you see | What to do |
| --- | --- |
| **Download update** | Start the download. When the size is known, the dialog shows downloaded size and percentage beneath the bar. At 100%, SpotDesk checks the download. |
| **Restart to update** | Restart when you’re ready. Playback on this computer stops during the restart. |
| **Download from GitHub** | Follow the package-manager guidance for your installation, or use the button to find the newer package on GitHub. |

Closing the dialog keeps a download running. **Download updates automatically** downloads eligible updates in the background. You choose when to restart. See [update troubleshooting](troubleshooting.md#i-cannot-update) or [portable copies](_reference/settings-and-files.md#portable-copies).

### Starting with your computer

**Settings > General > Start with your computer** opens SpotDesk when you log in. **Open window** opens it as you would; **Start in tray** starts it without a window, ready for media keys and the tray icon; on macOS it reads **Start in menu bar**. **Off** leaves your login alone.

The setting is your system's own list of what starts at login, read back each time Settings opens, so turning SpotDesk off there (System Settings on macOS, Task Manager's Startup apps on Windows, your desktop's autostart settings on Linux) shows here too.

- **Start in tray** needs **Keep playing when closed**: without it nothing could bring a hidden window back, so the window opens instead. The window also opens when no panel shows the tray icon within 30 seconds of logging in.
- **macOS** asks you to allow it in **System Settings > General > Login Items** when it holds the item for approval; the row says so until then. It needs macOS 13 or later and the app from the disk image or Homebrew.
- **Flatpak** asks the desktop's background portal, which may ask you first. A change made later in the desktop's own settings is not seen by SpotDesk.
- If SpotDesk is already running when the login entry runs, nothing happens: it stays where it is.

### Windows taskbar controls

Hovering SpotDesk's taskbar button offers **Previous**, **Play/Pause**, and **Next** beneath its window preview. They control the same playing device as the player bar, update immediately, and are disabled when there is no song or the device refuses controls. The icons follow the system appearance and display scaling.

Clicking or double-clicking the Windows tray icon shows and raises SpotDesk. Use **Show or hide SpotDesk** in the tray menu to hide it again.

Closing to the tray removes the window and its preview. Reopening the main window or switching to the Winamp window creates its controls again. Media keys and the system's now-playing controls continue working while the window is closed.

For the Winamp mini player, turn off **Show in taskbar** under **Settings > Mini player**, or **Show in taskbar** in its options menu. The choice survives restarts. The mini player stays visible; the tray icon, **Ctrl+M**, the skin logo, and launching SpotDesk again remain ways to reach the app. Returning to the main window always restores its taskbar button.

Changing the option while the mini player is open replaces that window while playback continues. This setting is available on Windows and in Linux X11 sessions, where it hides the mini player from panels and task switchers that follow the window manager's skip-taskbar state.

Wayland has no standard way for an app to leave the taskbar, so the option is not offered there; use your desktop's window rules instead. It does not change the macOS Dock.

A window saved on a display that is no longer connected opens on the primary display instead: on Windows and X11 it moves to the middle of the primary monitor as it opens, and on macOS a position whose title bar would be on no screen is not used. Positions on connected secondary displays still restore. Reinstalling preserves settings; it is not needed to recover a position left on an unplugged display.

### macOS menu bar and Dock menu

Click SpotDesk's menu-bar icon to open its menu. From there you can show or hide the window, control playback, or quit SpotDesk. The menu opens from either a primary or secondary click, as other macOS menu-bar items do. It stays available with the main window open, with the Winamp mini player, and after closing the window to the menu bar.

SpotDesk also shows its Dock icon when run directly through Cargo, without an installed app bundle.

Right-click or Control-click SpotDesk's Dock icon for **Play** (or **Pause** while music plays), **Next**, and **Previous**, above the standard Dock items. They control the same playing device as the player bar and keep working while the window is closed to the menu bar.

#### Menu bar only

Turn off **Show in Dock** under **Settings > Playback on this computer** to run SpotDesk from the menu bar alone. The Dock icon goes at once, without a restart, and the window stays open in front. SpotDesk then also leaves the Cmd+Tab switcher and shows no menu bar of its own while you use it, as other menu-bar apps do. Its keyboard shortcuts, including Cmd+Q, Cmd+comma and copy and paste, keep working in the window.

The menu-bar icon stays: it is how you show the window again after closing it, and how you quit while the window is closed. Opening SpotDesk again from Finder or Launchpad also brings the window back. Turn the setting on to put SpotDesk back in the Dock. The choice survives restarts, and SpotDesk starts without the Dock icon; the Dock may show it for a moment as the app launches. This option is only on macOS.

### Keeping the mini player above other windows

**Always on top** works on Windows, macOS and X11. On Wayland the app's controls are unavailable, because your desktop manages which windows stay above others. Use your desktop's window rule or shortcut instead. In KDE Plasma, configure **Keep Window Above Others** under **Settings > Keyboard > Shortcuts > Window Management**. Your saved preference remains available when you use SpotDesk on Windows, macOS, or X11 again.

The top bar reserves room for the device and update badges beside Search. In narrow windows those badges show only their icons. The bar stays above the page. Library, Queue and Lyrics keep their full height.

When the window narrows, Library, Queue and Lyrics give up width before the top bar runs out of room, and return to the widths you chose once it widens. With Queue or Lyrics open, the window cannot be made narrower than the room they need beside the page. Hover to read the device name or available version; click to open the device picker or update window.

### MacBook notch widget

On macOS machines equipped with a display notch, SpotDesk displays an interactive Now Playing floating island under the notch when the main window is minimized, in the background, or closed to the tray.

Hovering over the notch expands the widget with album artwork, title, artist, elapsed and remaining time, a seek bar matching the player bar, and playback controls (shuffle, previous, play/pause disc, next, repeat, save to library, and Spotify Connect device). Scrubbing the seek bar seeks within the playing track.

When music is paused, hovering still reveals the controls so you can resume playback directly from the notch.

To turn on the notch overlay, search Settings for **MacBook notch widget** and enable it.

## Keyboard, accessibility and commands

### Keyboard and screen readers

Right-click a search, filter, settings or playlist-editing text field for **Cut**, **Copy**, **Paste** and **Select all**. Cut and Copy require a text selection. The usual keyboard shortcuts, including Undo, still work. Ctrl, Cmd and Alt arrow keys move the caret while a text field has focus. Playback and navigation shortcuts on those keys remain available from song rows and other controls.

The main window provides screen-reader names for playback controls, library and song rows, menus, sliders, and settings switches. `Tab` and `Shift+Tab` move keyboard focus, shown by an outline. `Enter` activates the focused control; on a song row, it plays that song. The row's **More** button opens its menu from the keyboard too.

In a playlist, album or Liked Songs, focus a song row and use the up and down arrows to move between whole rows in the displayed order. Rows scroll into view as you move; Enter plays the focused song. Tab still reaches artist links and each row's Like and More controls. Arrow navigation selects only the destination song.

Hold `Shift` with up or down to extend or shrink the selection from its anchor. Press `Delete` to remove selected songs from a playlist you can edit, just like **Remove from this playlist**. On macOS, both `Delete` and `Fn+Delete` work. Text fields, dialogs and open menus keep Delete from acting on the list.

Press and hold the player bar's volume slider to update local volume without moving the pointer. SpotDesk's own Soloist follows a drag as you go; other remote volume is sent on release. Both keep your chosen level while Spotify updates, including during rate limits. Fresh updates can confirm the level or show a change made on another device.

Some speakers, Sonos among them, report the old level for a few seconds after a change, so for six seconds the slider keeps your level over such a report. If the volume request fails, an error appears and the slider returns to the reported level. The seek slider previews on press and seeks on release.

Spotify's playback engine owns decoding, buffering and track transitions. SpotDesk does not apply the inherited in-process fade or gapless settings.

Left and right arrows adjust a focused volume slider by five percentage points, or the seek slider by one percent of the song. Screen readers can also read and set these sliders' values. `Ctrl+F` (`Cmd+F` on macOS) focuses search. `Space` plays or pauses the current song even when a song row or control has focus. Text fields keep Space for typing. Unmodified letter shortcuts still yield to the focused control.

This is the first part of screen-reader support. Windows testing with NVDA remains tracked in [#262](https://github.com/TharukRenuja/SpotDesk/issues/262). Winamp skins do not yet have equivalent accessibility coverage.

### Keyboard shortcuts

Open **Keyboard shortcuts** from the account menu or press **?** to see the full list for your platform.

| Task | Shortcut |
| --- | --- |
| Play or pause | **Space** |
| Search | **Ctrl+F** (**Cmd+F** on macOS) or **/** |
| Toggle the Library sidebar | **Ctrl+B** (**Cmd+B** on macOS) |
| Open the queue or lyrics | **Q** or **L** |
| Toggle fullscreen lyrics | **F** |
| Open the Mini Player | **Ctrl+M** (**Cmd+Shift+M** on macOS) |
| Move between songs in a list | **↑** / **↓**. Hold **Shift** to extend the selection. |
| Move focus or activate a control | **Tab** / **Shift+Tab**, then **Enter** |

Text fields keep their usual editing keys. See [Using SpotDesk](using-spotdesk.md#keyboard-shortcuts) for more shortcuts.

### Controlling it from the command line

The `spotdesk` command controls the copy already running, on every platform. Most control commands print nothing on success. Status commands print information you can use in scripts.

```
spotdesk play-pause          spotdesk volume 40
spotdesk play                spotdesk volume-up [percent]
spotdesk pause               spotdesk volume-down [percent]
spotdesk next                spotdesk mute
spotdesk previous            spotdesk shuffle [on|off]
spotdesk seek 15             spotdesk repeat [off|context|track]
spotdesk seek -- -15         spotdesk like
spotdesk seek-to 90          spotdesk play-uri spotify:playlist:37i9…
spotdesk show                spotdesk transfer <device-id>
spotdesk now-playing [--raw] spotdesk devices [--raw]
spotdesk play-search <words> spotdesk play-search --kind artist <name>
```

`shuffle` and `repeat` toggle when used without an argument. Pass a state to set it directly. `like` adds or removes the playing track from your library.

`play-search` searches Spotify and plays the best match: a song, or with `--kind album`, `artist`, or `playlist`, one of those from the start. It shows a message instead when nothing matches.

`now-playing` prints one readable line. `--raw` prints tab-separated fields: state, title, artists, album, position_ms, duration_ms, volume, shuffle, repeat, art_url, saved, and device. `saved` is `yes`, `no`, or `unknown` while loading. New fields are appended to keep older scripts working.

`devices` lists Spotify Connect devices with the ID first and the active one marked with `*`. `--raw` prints JSON. The command refreshes the device list, so the first call after startup may be empty. Run it again if needed.

A verb exits non-zero when SpotDesk is not running.

`spotdesk <link>` opens a Spotify link, a `spotify:` URI or an `open.spotify.com` address, in the running app, or starts the app on it. This is what the desktop runs when a link is clicked. On Linux, SpotDesk is also an MPRIS player, so `playerctl --player=spotdesk play-pause` and media keys work too.

Launchers such as Raycast or Alfred, and the Stream Deck plugin, can use these commands. They reach SpotDesk through a private channel only your user can open (on Windows, a loopback port that answers only requests carrying a random token). Use the command rather than the channel itself.
