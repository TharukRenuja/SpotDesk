---
title: How SpotDesk connects
description: Spotify sign-in, playback and updates in the SpotCore fork.
nav_order: 1
---

# How SpotDesk connects

Technical reference for Spotify sign-in, playback, account services and player recovery.

## Sign-in and setup

SpotDesk compiles the SDK's process supervisor into the application. An internal `--spotcore-engine` invocation runs it before CLI parsing, single-instance checks or GUI initialization. Browser helpers use that invocation by default, so no separate `spotcore-engine` executable or extraction step is required.

Explicit `SPOTCORE_LAUNCHER` overrides remain supported. Qt/Chromium backends, their runtimes and Widevine remain external; Native Soloist startup is unchanged.

**Log in with Spotify** opens SpotCore's interactive login window. Complete Spotify's sign-in. SpotDesk verifies the account and saves its credentials before automatically closing that dedicated window. A failed credential save leaves the window open for manual closure.

The window requests a centered 520 × 720 size, reduced on smaller screens; the window manager controls final placement. **Use an sp_dc cookie instead** expands a masked field for an existing Spotify session cookie. Treat that cookie as a password.

## User profiles

Friends Activity opens from the toolbar button immediately before the profile button. Settings opens from the gear at the right of the active account row in the profile menu. The profile and Settings controls have separate click targets. Friends Activity offers a Start a Jam card for Premium accounts when no Jam is active; starting a Jam uses the existing playback and invitation flow.

Click the active account row in the account menu to open its native profile. There is no separate Go to profile menu entry. In Settings > Accounts, the chevron expands or collapses an account's playback configuration. Clicking its name, avatar or row leaves the editor unchanged. Other account rows in the account menu still switch accounts.

Spotify user links open native profiles for any user. Profiles read public playlists, followers, following and available recently played artists through SpotCore's user-profile service. The signed-in user's profile also requests monthly top artists and tracks, marked Only visible to you. Those private requests are never made while viewing another user.

Missing sections are shown as unavailable rather than as an empty list. Profile playlist artwork accepts Spotify image identifiers and skips empty image entries. Missing or unusable artwork is filled from playlist metadata, with at most four concurrent reads and a five-second budget.

A failed lookup leaves the playlist card available without delaying the profile indefinitely.

The Follow/Following button updates immediately and rolls back if the write fails. Old reads cannot overwrite a pending change. Profile caches are cleared on account changes. The compact profile menu offers sharing and reporting, without duplicate follow actions, refresh, or unsupported blocking controls.

On the signed-in user's profile, Account settings opens Spotify's account overview in the browser. Enlarged round artwork keeps its circular shape. Report profile opens Spotify's reporting instructions and does not submit a report. Copy link uses Spotify's profile URL.

Edit profile opens a name/photo dialog using the playlist artwork picker and preparation pipeline. Photos need at least 300 pixels per side and are cropped to a square before JPEG encoding. Profile photos preserve their source resolution up to 2048 pixels per side without upscaling, with a 10 MiB upload limit.

Playlist covers retain their separate 640-pixel and payload limits. SpotCore's users.update_profile sends the current account's name update to the identity service and uploads/assigns a selected photo through Spotify's image service. Name and image writes are not atomic.

A failure stays visible in the dialog and triggers a profile read to reconcile partial success. The request layout follows Spotify's Web Player, but live account verification remains required.

## Saved accounts

The profile menu's **Add account** opens a fresh login, preserving existing saved sign-ins. Saved accounts show their names and photos in that menu and on the sign-in screen. Selecting one saves the old account before closing its owned player. The UI immediately clears its queue, Jam, lyrics, searches and cached views.

The selected account opens without automatically playing or transferring music. A failed switch leaves saved credentials available for retry.

Account playback controls align at the right of each row. Editing a Soloist key replaces the mode selector with a compact masked input that shrinks to fit the row; an empty input offers Cancel. Mode choices align left with the Premium lock at the right. Updating the active account's key asks before restarting Native playback.

The new key remains in memory until confirmation and is discarded on cancellation. Spotify may require allowing the connection and selecting SpotDesk again after the restart.

Only one account is active. Each SDK account keeps its own credentials, Soloist key, browser profile, native state, device identity and native executable. Switching uses saved pairing and never requests pairing itself. The installed engine helper can serve those separate sessions. Authenticated switching between two Premium accounts still requires live verification.

**Remove** removes that account's SDK credentials and player profile, leaving other accounts signed in. Its account-owned local UI history remains on disk for a later sign-in to the same identity. Temporary login profiles are discarded when the attempt completes or fails. A process crash can leave a temporary profile in the state directory; it is never reused for another sign-in.

Search history, pins, local library ordering, playback session data and local listening history are stored per account. Shared settings retain appearance and window preferences. Older private state is adopted only when its cached rootlist identifies that account; unverified legacy files are left untouched.

Background replies are tied to the session that requested them. Signing out or starting another sign-in retires pending account replies, including queue, lyrics and library results. App-wide work such as updates continues.

The SDK owns authentication and renewal. SpotDesk no longer registers a personal Web API application or runs the old Client ID and librespot approval flows. A missing browser helper, cancelled login or rejected cookie remains visible on the sign-in screen so the operation can be retried.

Premium accounts are offered Soloist for native playback. Enter a personal Soloist key or choose **Skip for now** to prepare Web playback. Free accounts go directly to Web playback. Soloist is recommended, not required. A failed native connection shows its reason and permits retrying the saved key or skipping.

The native setup attempt uses services mode, so failure does not launch Web playback before the listener chooses it. Switching to a registered Soloist receiver is attempted by the SDK; a fresh installation may still need one-time pairing through Spotify. Device transfer alone does not prove pairing.

The ready screen appears only after a local playback device is reported ready. **Start listening** opens the library. Saved accounts restore through the SDK without repeating the introductory screens. A key can also be supplied or replaced in the existing playback section of Settings.

Saved accounts open Home and show cached library, Home shelves and Liked Songs before playback finishes connecting. The last browsing page is not reopened; live playback and queue state are read from Spotify without transferring playback or automatically restoring the saved queue. Cached playlist rows are revalidated against Spotify's snapshot before reuse for writes.

Cookie-backed restoration shares one SDK HTTP client between early reads and account/player startup. Valid saved tokens are reused from the protected account store; the SDK renews them through the cookie. Public bootstrap information has a bounded 24-hour cache in the account session’s `cache/cookie-bootstrap.json`, without user cookies or access tokens. A rejected recipe triggers rediscovery.

Cookie-backed accounts verify HTTP services independently of player startup, so browsing and metadata reads can continue while Soloist connects. Background service reads run four at a time; live playback and queue reads do not wait behind them. Playback commands and mutations remain ordered.

The current and next few queue covers are prefetched, except on metered connections. Home refreshes in the background once per session, with its existing ten-minute refresh threshold. Each account remembers its explicitly selected Web/native mode.

For saved cookie sessions, the SDK starts the selected player alongside account verification, and exposes the session only after identity verification succeeds.

The bottom-right toast stack first shows “Restoring session…”, then “Restoring playback…”, both with green spinners. Successful readiness shows “Ready to play” and enables playback controls. Failures retain a persistent Retry notice and keep playback and queue mutations disabled across buttons, shortcuts and external controls. Cached browsing remains available during restoration and recoverable failures.

Before the saved account metadata is read, a session-restoration view appears, not first-run login or setup. Restoration failures offer retry and sign-out. Account verification and playback readiness are separate: a playback-device failure does not sign the account out.

Interactive Soloist pairing runs only during explicit setup, using the official Spotify app's device picker. It is not an automatic cookie-pairing mechanism and is not attempted during ordinary session restoration.

## Playback and Spotify requests

For podcast episodes and audiobook chapters, the bottom player bar replaces shuffle/repeat with spoken-audio controls: playback speed, back fifteen seconds, Previous, Play/Pause, Next, and forward fifteen seconds. The seek buttons use `−15` and `+15` labels. Speed moves into the overflow menu when the center controls are narrow.

Seek and speed controls follow the active playback snapshot's capabilities and target the playing device. The progress clock uses the reported speed in both native and remote playback. Speed changes on this computer use the SDK’s local-player path; only another device uses an explicitly targeted Connect command.

Visible spoken-audio playback is checked every two seconds, with an immediate confirmation after changing speed. Opening or refreshing never reapplies a saved speed. Episode selections retain their known show context so Spotify can supply upcoming episodes. Music retains its existing controls.

Saved podcasts use Spotify's library filter ID `Podcasts & Shows`, rather than its display label `Podcasts`. The library’s `Your Episodes` collection opens saved episodes, not a podcast-show request. Individual request failures show an error and Retry; the offline page is reserved for the app’s connectivity status.

Timed lyrics start at the top and keep the active line vertically centered once it reaches the middle, with natural bounds at the end, in both the side panel and fullscreen view. Following adjusts when a line wraps or the viewport changes; manual scrolling still pauses following.

Podcast and audiobook discovery use Spotify's account attributes `hasPodcastsAvailable` and `hasAudiobooksAvailable` independently. An explicit false hides unsupported podcast discovery content. Audiobook entry points and the Audiobooks library chip require an explicit true audiobook flag; a missing flag keeps them hidden until Spotify confirms availability.

The flags are retained with account-scoped Home snapshots for reopening. Unsupported podcast shelves and library requests are skipped, and music searches omit podcast queries when podcasts are unavailable. Existing live queue entries remain visible and can still receive metadata.

Audiobook availability is not a promise that a particular book is purchased or included in the listener's plan.

Individual playlist entries can still return `RestrictedContent` when the account's audiobook category is available. Such entries remain unavailable; the category flag does not override the content's own restrictions.

The local SpotCore SDK owns Spotify services, native Soloist startup and Web playback. The adapter in `src/spotcore/` converts SDK models to the UI's models. The background runtime exchanges commands and events with the native interface; network calls, browser startup and credential writes do not run on the UI thread.

**Playback and services.** In native mode, Spotify data, lyrics, queue reads and playlist edits use HTTP services. Soloist supplies audio and its local playback clock. Native duration, artist and album metadata are converted from Soloist's decorated item fields; lyric following uses that same playback clock. Queue entries with sparse metadata are filled from loaded tracks without changing their order or row identity.

**Playlist rows.** Exact playlist edits retain Spotify row UIDs, including across unavailable slots. Playlist-row conversion also retains Spotify's addition dates and contributor identities. Blends and collaborative playlists show contributor names before Date added; dates are omitted when Spotify supplies none.

Playlist headers group owner and collaborator avatars and names before saves and track statistics. Blends credit their participants instead of Spotify.

**Pagination.** Opening a playlist loads remaining pages through the existing sequential pagination path while its view is drawn, stopping on errors or navigation away. The total duration appears once all rows are known and is reused from the playlist cache on later visits.

**Metadata and queue recovery.** Sparse queue entries and Home cards request missing metadata through HTTP services. Those lookups share a bounded session cache, preserve queue identities and order, and back off after failed reads. Recommendations convert the application's seed IDs to the typed Spotify URIs expected by the SDK.

Plain-list playback respects the selected occurrence and queues the remaining suffix in order. Queue refreshes follow native notifications, context changes and completed writes, with periodic reads retained for recovery. Sparse cached details cannot hide artwork already reported by the local player.

Spotify image identifiers (`spotify:image:…`) are converted to CDN URLs in both incoming service data and restored queue artwork; existing caches do not need to be cleared.

Native playback requires a freshly verified Premium account and a Soloist key. The SDK manages Spotify's Soloist distribution separately from the application. Web playback requires an SDK-compatible browser host and DRM support. Qt-based hosts require Qt WebEngine and a compatible Widevine installation. These runtime components are not embedded in the SpotDesk binary.

MilkDrop, projectM and SpotDesk's old Soloist process/audio adapters have been removed. Winamp and Windows Media Player skins remain. EQ, PCM visualizers and local-file playback are not supplied by this adapter. Skins do not imply those audio-processing capabilities are available.

## Stored data

SDK state is scoped under the application's `state/spotcore` directory. Account metadata and browser profiles are isolated by canonical Spotify identity. The SDK stores supplied cookies and Soloist keys in the system credential store. After browser login, the SDK attempts to verify and save an HTTP session cookie in the protected store.

When that succeeds, native playback can use services without keeping the browser running. If that handoff is unavailable, the SDK can retain browser-backed services for Web playback. SpotDesk rejects that fallback when native playback is selected and asks for another sign-in or an sp_dc cookie. The browser's own session data remains in its account profile.

SpotDesk does not log credentials or put them in ordinary settings JSON. Cookies are not passed through command arguments. The SDK's current Soloist protocol requires its key as a process argument, which can be visible to other processes running as the same user. Sign-out forgets the active SDK account and its profile.

The old credential readers remain for compatibility with existing installations; they do not authenticate Spotify requests or start another playback backend.

## Updates

Checks and release links target [TharukRenuja/SpotDesk](https://github.com/TharukRenuja/SpotDesk). Update work runs separately from the UI and reports both success and failure. HTTP requests have a 30-second timeout. No release, a network error or a GitHub rate limit must leave the update-check indicator running indefinitely.

Downloads still require signed release checksums. The fork's release-signing secret must match `assets/update-public-key.hex` before publishing installable updates. Merely changing the repository URL does not provide that signing key. Package-manager installations continue to use their package manager when the updater reports they cannot replace themselves.

Exact duplicate-row playlist editing, positional playlist insertion, countdown pages and custom proxies for Spotify SDK traffic remain unmapped. Existing proxy settings still apply to artwork and updater traffic. Unsupported legacy commands report an error rather than starting a second Spotify backend.

## Appearance defaults

New Windows and macOS installations follow the system appearance using their matching light/dark palettes. Linux keeps the built-in SpotDesk palettes. Existing settings and user-edited theme files are preserved. Windows Light/Dark, macOS Light/Dark and the dark-only Spotify-inspired palette are normal JSON custom themes with green accents.

The existing theme-folder and light/dark-pair support remains unchanged. The Appearance selector controls following the system or a fixed appearance; built-in pair entries are named SpotDesk Light/Dark.

Custom theme palettes may optionally set `player_bar` for a fixed player-bar background. Themes without it retain the existing panel colour and artwork tint. The Spotify-inspired theme uses charcoal content panels and a black player bar.

### Restoration and local playback readiness

Account services becoming authenticated completes the session stage, not the playback stage. The runtime then resolves the owned player through SpotCore's playback backend, rather than relying on the HTTP device list's local flag.

Discovery and state reads retry transient failures within a 60-second readiness deadline, while service reads and cancellation remain available. Ambiguous device identity and authentication failures stop immediately.

When no other device is active, startup prepares the owned device using a transfer with playback disabled. Another device's active playback is preserved. Explicit local Play activates the SDK-owned player before loading. A Ready event means the backend connection is usable even before its first local track snapshot; this prevents waiting for a snapshot that itself requires a Play command.

The UI keeps a green Restoring session spinner until account authentication, then a green Restoring playback spinner until readiness. A failure becomes a persistent Retry notice and leaves playback controls disabled. Cached browsing remains available. Successful readiness shows Ready to play and enables controls. Retrying immediately returns to the appropriate loading stage.

## Playback command recovery

Web playback state continues to refresh through SpotCore while a command is waiting. Older buffered snapshots cannot overwrite a more recent observation. After event loss, both Web and native playback forward the recovered local snapshot to the interface.

Waiting track selections are superseded by the latest selection; Next and other distinct commands retain their order. Play and Pause send explicit intent rather than toggling a cached SDK snapshot after activation.

Playlist episode rows retain their typed SpotCore show and duration metadata. SpotCore fills sparse episode details with up to four concurrent reads and an eight-second per-page budget. Failed detail reads preserve the base playlist rows instead of making the entire collection fail to load.

Radio pages use SpotCore's typed radio-track resolver over the shared HTTP service session. Station contexts are resolved as contexts rather than passed to playlist GraphQL queries. Radio reads run separately from playback command and event processing, so opening a radio page does not pause state updates.

Pinned collection controls and table headings use the middle viewport width with 12-point side insets, independently of the page body padding.

Jam hosting uses SpotCore’s authenticated Jam API. Start is offered above the Connect device list and checks for an existing session before creating one. The active Jam shares the queue sidebar, with Invite, End and guest playback permissions. Invite links and QR codes remain in memory and are cleared on account reset; QR encoding runs locally.

While this account is in a Jam, session state refreshes every ten seconds because HTTP services have no Jam push stream. Restored sessions rebuild a full Spotify share link and QR code from a reported join token or URI, without needing the short-link service. If Spotify returns no invite credentials, SpotDesk cannot invent a valid invite.

A confirmed guest also rechecks invite membership when the current-session endpoint temporarily returns no session. While signed in outside a Jam, the app checks every thirty seconds to discover sessions joined on another device. Requests have a thirty-second deadline and stale account responses are ignored.

A deliberately opened Jam invitation appears as a centered modal dialog, with listener avatars without a filled background, On SpotDesk and On Host’s Device choices, then Not Now and right-aligned Join Jam. Normal-height windows size the dialog to its contents. Short windows scroll only the body, keeping both buttons outside the scroll area.

Missing listener metadata is shown as unavailable. A Free account sees the local option locked with a Premium indicator. Joining requires an explicit click; the dialog can be dismissed while no join request is pending. Toasts retain their normal bottom-right position.

Join uses SpotCore's authenticated request API and the same join endpoint as its Jam helper, but supplies this SpotDesk instance's receiver explicitly for local playback. Host-device control uses SpotCore's `join_as(token, false)` helper, which also records the guest command receiver inside the SDK without requesting local audio.

Missing local readiness produces an error rather than silently joining on another receiver. The selected playback target stays in memory because the session body does not report that choice back.

End and Leave pass the selected session ID to the SDK service instead of letting it infer a possibly different current session. Join/End/Leave then poll the account's session for confirmation within the existing thirty-second request deadline. A Join must match the invited session.

A join response or refreshed invitation that explicitly lists this account as a member can also confirm membership when the current-session endpoint lags. An End/Leave must stop reporting the selected session. A successful HTTP acknowledgement alone does not clear the Jam or report success.

Failed confirmation retains the existing session or invite and shows an error. Mutations are sent once; only confirmation reads are repeated. Passive refreshes do not disable explicit controls: End, Leave and Join supersede their serial, while other mutations remain serialized.

This prevents an End confirmation from being silently dropped when a background poll starts. These target and confirmation changes still require live host/guest verification.

The host’s “Let others change what’s playing” switch reaches the guest as `queue_only_mode`. A guest that plays on the host’s device sends transport and queue writes to that receiver, never to this computer’s player; when the switch is off the transport controls are dimmed, a tooltip says the host withholds them, and queue adds still work.

Spotify can still reject a guest command, which is reported as an error rather than retried. The session is polled every ten seconds so a switch flipped by the host reaches the guest. Known sessions are refreshed from the account's current session rather than the active device's Jam status.

Permission changes report themselves as a toast, including the first explicit restriction when the earlier session omitted the permission flag. Ending a Jam asks for confirmation first.

The Jam member list reads `session_members` from the existing session refresh. It uses server-provided account names and image URLs, deduplicates accounts, and loads avatars through the existing artwork loader. Opening or collapsing the participants card does not make another Jam API request.

Jam removal controls appear only when Spotify reports this client as host, and never for the host’s own row. Before removing a participant, the runtime reads the current session again to check host status and membership, calls SpotCore’s removal method, then refreshes the session. Failures keep the participant visible and show an error; the SDK removal operation still needs live verification.

The active lyrics path uses only SpotCore’s Spotify color-lyrics service. Legacy LRCLIB helpers remain in the source but are not called by the runtime.

Lyrics reads run independently of playback events with a ten-second request deadline; the UI also stops waiting after twelve seconds if runtime delivery is delayed. 404s, empty responses and expired lookups show No lyrics. Other failures remain visible between the existing bounded retries. Spoken audio skips the request.

Only explicit instrumental flags or music-note-only responses identify a track as instrumental; a missing transcription alone is not treated as proof.

Timestamp chapters load for the restored or current spoken item independently of the player controls. Failed reads can retry when playback reconnects. Timestamp chapters use Spotify's extended display-segment metadata, requested through SpotCore's authenticated raw HTTP service with protobuf content negotiation.

Only responses for the current item with podcast-chapter decoration are drawn; Music+Talk song segments are excluded.

If no segments are available, the episode metadata's description is checked for Spotify's documented manual chapter format: [zero start, at least three ordered titles, thirty seconds between starts](https://support.spotify.com/us/creators/article/episode-chapters/). The request has a twenty-second deadline and rejects stale item/account responses.

Markers use the current item's position and duration. Seeking never selects another playable item. Missing metadata leaves the ordinary progress bar unchanged.

Radio station rows with missing artist names use SpotCore’s bounded catalog metadata completion, preserving row order and artist links beneath track titles. The catalog’s separate first-artist and other-artist groups are combined in order without duplicate credits. Later track metadata also refreshes cached radio rows.

Selecting Search in the sidebar or clicking the search field opens Search at the top while retaining the query. Empty browse results retry once within the existing request deadline, then show a retry message rather than leaving an empty Browse all section.

Selecting a single podcast episode or audiobook chapter starts that playable URI, not its parent show/book as a generic music context. Native playback uses the Soloist single-item command. A saved resume point is sought only after the native player reports the selected item. Web and remote playback use the selected item URI with its resume position.

Music and multi-item list requests keep their existing context path. These spoken-audio start paths still need live verification.

The Connect picker highlights the reported active output. A saved selection or local playback being available does not by itself mean that device is listening.

Open **Friends Activity** from the profile menu to view friends in the right sidebar. Settings remains available through the top-bar gear.

Browse category shelves fit their card columns to the middle panel width, including when a right sidebar is open.

Use the gear beside an account in the profile menu to open **Settings > Accounts**. Each session has a collapsed playback editor. Engine uses the Spotify Web player; Native requires Premium and a Soloist key. Key edits remain masked and go to the system credential store. Removing a key requires confirmation and selects Engine.

Changing the active account's player restarts its player without starting playback. The built-in Light and Dark themes retain their original Spotifast credit.

Premium accounts can start a Jam from a song, playlist, album or artist menu. The selected item starts first; Jam creation waits up to eight seconds for Spotify to confirm that playback. Free accounts do not see these actions. Collection toolbars group Radio, Start a Jam and Share into More when all three apply.

## Settings navigation

Settings preserves the library sidebar's visibility, width and filters. The top bar's Back/Forward buttons navigate between Settings and other pages. Horizontally scrollable chips select General, Accounts, Appearance, Mini Player, Playback & Storage, or Updates & About. Sections use the available content width and their rows stack on narrow windows.

Search covers all categories, and changing a category resets the Settings scroll. General includes library layout; Mini Player owns skins and mini-player controls. Automatic update checks and background update downloads live under Updates & About.

Accounts replaces the Saved sessions modal and owns account selection, player preference and Soloist keys. Add account starts the existing login flow; key removal and sign-out retain their confirmation dialogs. Unsupported custom Spotify proxy controls are omitted. Existing stored preferences remain readable.

### Playback settings limits

Streaming quality is read from the current player's session. Engine selections call SpotCore's Web Player quality method and read back its reported level. Free accounts stop at High; Premium Engine accounts also get Very high. Reads and writes time out after ten seconds.

Account and engine changes invalidate old responses; confirmed Engine choices are saved in the account's UI preferences, separately from shared app settings, and applied once when that account's Engine reconnects. Failed writes keep the previous saved choice. Native mode never applies the saved Engine preference.

Native quality reads use the receiver owned by this session, with the fixed nested `device_descriptor` request. All quality levels, including Lossless and Hi-Res Lossless, remain visible but disabled in Native mode. The description explains that this app cannot change Native quality yet and displays the preference reported by Spotify.

The disabled list does not indicate account entitlement or delivered audio. A configured preference does not prove delivered bitrate or audio format. No quality write was sent during implementation.

Equalizer controls are omitted from Settings because neither Engine nor Native has a verified working EQ path. Spotify accepted and returned temporary Native EQ settings during testing, but an audible effect could not be confirmed.

Private session, sharing/profile controls and explicit-content preferences need verified Spotify read/write support. They are not represented by local toggles. The current integration exposes no controls for gapless, normalization, crossfade or Automix, and has no active DSP path for mono output. These controls stay omitted.

Downloads, offline audio, video/Canvas and local-file playback are outside this streaming-only settings pass.

The Settings title, search and category chips stay fixed while the content below scrolls. Settings search sits beside the page title at the right edge. Its search icon expands the field to the left, using the collection filter interaction. Collapsing the field retains the query; Escape or five seconds without input collapses it.

In Settings and collection filters, a nonempty query replaces the search icon with a clear button. Clearing keeps the field expanded and ready for typing.

Account settings list the active account first. The accounts share a rounded container with row separators and Add account beside the heading. The gear opens right-aligned playback controls; only one account editor is open at a time. Soloist key controls appear only for Premium accounts set to Native. Account avatars have no Premium ring. Only Premium accounts show a small rounded tier chip; Free accounts have no tier badge.

Storage displays paths up to 40 characters, ending longer paths with `...`. Hovering a storage row reveals its full path, which remains searchable.

White and black tray icons use the cropped monitor mark, enlarged and centered with a small margin so it remains legible at small panel sizes.

While switching sessions, the destination account photo and name are centered in the app with an indeterminate loading ring around the photo. Missing photos use the account icon. The ring does not claim percentage progress.

Fullscreen lyrics use built-in light or dark styling to follow the selected colour mode. Both use the blurred album cover; light mode keeps its colours through a translucent white veil rather than a nearly opaque wash. Titles, artists and queue rows use dark foregrounds in light mode.

Playback discs and seeking use the fullscreen lyrics accent, with contrasting play/pause icons. Light-mode accent text is checked against the darkest backdrop allowed by the veil. In Appearance, Lyrics highlight colour offers Default, Theme, Artwork, and Custom. Custom uses the colour picker with hex entry.

This override changes highlighted lyrics and fullscreen playback controls, including when the app theme locks its own accent. Accent changes request a repaint immediately. Selecting artwork colours requests the full extracted palette even when a previous session restored only its tint; the arriving palette updates the highlight without waiting for a track change.

Leaving fullscreen restores the selected theme. The artwork background still follows the playing item. The immersive layout has no bottom player bar. The progress bar sits above larger playback controls below the album artwork. The queue toggle sits beside Exit fullscreen, after Follow when shown.

Connect sits at the lower left with its popup anchored above it; volume/mute sits at the lower right. The artwork group reserves space for its controls. Short or narrow windows use compact controls below the track heading. The normal player bar is unchanged.

The artwork, lyrics and queue form one centered group with equal outer margins, balanced top/bottom space and 32-point gutters. The queue has no scroll-edge shading. Queue Recent tabs use a transparent outline in both selected and unselected states.

Playback reports that omit volume retain the last reported level for the same receiver, or use its reported device-list level during restoration. Missing volume does not acknowledge a pending volume change or copy a different receiver’s level.

## Library creation and playlist details

Artist discography categories display one horizontal row. Arrow buttons page through the row and disable at either end; trackpad and Shift-wheel scrolling remain available. Each category retains its horizontal position. Loading a new category reserves the preceding row's height.

The library plus button offers Playlist, Blend, Folder and Premium-only Jam. Mixed Playlist is omitted. Library search expands across the existing header row, hiding its other controls. It collapses after five idle seconds, keeping its filter, just like collection filters. Escape or the empty field's close button restores the header.

Playlist creation uses the same dialog from the library and Add to playlist menus. It accepts a title, optional description, selected cover and public/private choice. Image preparation uses the existing bounded JPEG pipeline on the runtime.

Creation retains the selected cover and requested tracks even if its dialog is dismissed; the cover uploads after Spotify returns the new playlist identity. Edit details uploads its selected cover when Save is pressed, without a separate upload step.

Owned playlist menus separate access (public/private) from profile publication. Opening the menu reads access, publication and taste-profile state through SDK services. Results are cached for thirty seconds and cleared on account changes. Each direct menu item offers only the opposite of the known state. Unknown flags stay disabled.

Writes update the shown state immediately; a failed write rereads Spotify, including partial permission changes. Every library playlist, including one owned by someone else, offers Move to folder. Dropping a playlist on a folder in list or grid view uses the same Spotify-backed move, never a local-order change.

Move to folder uses the same search-field popup styling as Add to playlist, listing matching folders and the library root. Share copies links immediately for all content types; songs retain a separate Copy details submenu. Folder changes show optimistically and hold stale reads for up to ten seconds; failed writes restore the preceding tree.

Successful library writes immediately refresh both playlist metadata and folder hierarchy. Tree replies carry a generation so reads from before a newer refresh, folder write or account switch cannot remove the current folders. Signing in also reads the hierarchy without waiting for the whole playlist list to finish.

Blend's invitation dialog uses the signed-in account image. Invite requests a Spotify invitation and copies only its validated Spotify URL to the clipboard. The generated URL remains in a selectable, read-only field with an inline copy button. A copy briefly shows an accent-coloured check before returning to Copy.

The response uses Spotify’s `invite` field; link generation and parsing were verified with a saved Premium account without sharing the invitation. Folder writes still need live verification.

Accent colour choices include Classic, Theme, Custom colour and Album artwork. Custom colour shows a circular swatch. Opening it shows a full-width spectrum and hue strip without RGB fields, followed by one Color/hex-entry row accepting three or six digits, such as `#fff` or `#1ed760`. The account avatar uses a two-pixel surround.

## Profile and discovery navigation

Profile views, contributor lookups and Jam members prefer Spotify’s large avatar when supplied, falling back to the smaller image if necessary. Saved-account photos select a source suitable for larger displays. Follow and Following use accent text and an outline, with a hover fill.

Horizontal card shelves and chip rows offer arrow buttons when content overflows. Left/Right keys scroll the row under the pointer while no text field has focus; the ordinary mouse wheel scrolls the page instead. Library filters remain on one row. Chip-row arrows share the chips' vertical center and appear only on sides with more content to scroll into view.

Browse category grids fit the available middle-panel width. Browse pages and spoken playlist rows request their next page as the end comes into view.

Playlist menus expose profile publication and taste inclusion for other people’s playlists through the same Spotify services as owned playlists. Editing details, access and deletion stay restricted to owned playlists. Unknown server flags remain disabled until read. Queue, Friends Activity and side-panel Lyrics share the chosen panel width and resizing limits; old settings files remain readable.

The Audiobooks library filter reads Spotify’s Audiobooks library category separately from Podcasts & Shows. Opening a book preserves its audiobook URI and reads chapters through the SDK’s book-chapter service. Account availability does not grant access to a paid book or override Spotify’s restrictions.

### Audiobook and collection identities

Spotify can return an audiobook with a `spotify:show:` URI. Chapter requests use its metadata type, rather than relying on an `audiobook:` URI prefix. Chapters read their parent from `audiobookV2.data`; podcasts continue using `podcastV2.data`. Book entries in playlists keep their author, description, cover and reported book duration.

Audiobook and chapter links retain their resource kind. Missing duration stays unknown rather than being presented as a music track. Supplementary book metadata reads share an eight-second page budget and preserve playlist occurrence IDs, contributor identities and addition dates.

Selecting a whole book resolves its first chapter before playback. Direct chapter selections keep their own URI and resume position. Whole-book selections currently start at chapter one; the adapter does not guess a server resume chapter. Explicitly unplayable chapters are rejected and Spotify remains responsible for plan, purchase, listening-hour and regional restrictions. Category visibility grants no entitlement.

Your Episodes recognizes the collection URI and Spotify's canonical saved-episodes playlist identity, independent of the collection's display name. Both open the saved-episodes reader, never a podcast-show metadata request.

When Browse returns no usable cards through the SDK's fixed response paths, a single fallback read accepts wrapped category cards and plain-text titles. It does not invent missing categories or use another account's results.

If no cards can be read, the error includes only GraphQL response field names and union types for diagnosis, without credentials or private response content. This fallback still requires verification against the failing US Free account.

Shuffle and repeat show the latest choice immediately. Each write carries a request identifier, so an older reply cannot settle a newer choice. State reads started before the write completes do not undo it. A rejected write is reconciled from a fresh state read without guessing a fallback or changing the other control.

If a successful write remains unconfirmed after ten seconds, the next fresh state read reports that failure and shows the receiver's actual mode. Local engine echoes remain held until they catch up with the confirmed receiver state. Adjacent queued changes to the same mode are collapsed without crossing playback or device commands.

A Smart Shuffle 403 suppresses that choice for the current receiver and context until the account resets or another receiver or context is used. A transient network failure does not disable it.

Spotify's Connect capabilities currently report ordinary shuffle permission as Smart Shuffle availability in SpotCore; that does not establish account or context eligibility. Native repeat and shuffle mode changes use SpotCore's explicitly targeted Connect commands.

Repeat sets both repeat flags together; the full shuffle mode clears Smart Shuffle enhancement when returning to ordinary shuffle or Off. This retains compatibility with the published v0.2 SDK, whose implicit native repeat route rejects the command. The app does not transfer playback for a mode change.

Fresh Connect permissions for the same active local receiver override cached local Smart Shuffle capability, while older reads, another receiver's permissions and Spotify rejections cannot enable it.

The account popup uses compact full-width profile and account-switch rows with an accent hover state. Configuration and sign-out controls live in Settings; sign-out continues to require confirmation.

Settings categories share the library chip row's keyboard navigation and directional overflow arrows; the mouse wheel scrolls the page there rather than the chip row sideways. The Appearance theme row places a folder icon before the dropdown to open the themes folder. The separate folder and theme-authoring guide buttons have been removed.

Mini Player is a separate Settings category; its controls no longer appear under Appearance. Each skin family has one horizontal shelf of fixed-width previews. Collection links align to the right of the family title, and the shared shelf navigation places arrows beside the caption only when the cards overflow.

Keyboard navigation, Shift-wheel and trackpad scrolling, selected-card state and lazy preview requests use the existing shelf and skin-preview paths; a plain wheel scrolls the page. Import and installation paths are unchanged.

Skin shelf captions align left. Vertical wheel input over a shelf scrolls the Settings page, as over every horizontal row; Shift-wheel, trackpad and the arrow keys move the row.

The fixed Settings header has a smaller bottom gap. Expanding an account grows its existing card beneath the account header. Playback Mode is on the left and Key controls are on the right, stacking when they cannot fit. The mode selector remains available while editing a key; changing modes clears any unsaved key draft.

Key masking, validation, update/delete confirmation and logout confirmation are unchanged. Clicking the name or avatar does not toggle the expanded controls.

The bottom player bar's rightmost optional control opens Mini Player with a small-window icon and the existing Ctrl+M (Cmd+Shift+M on macOS) shortcut hint. The top bar no longer duplicates this control. Lyrics fullscreen stays on the lyrics panel's expand button; its exit controls and keyboard shortcuts are unchanged.

The mini-player button retains the previous narrow-window fit threshold, keeping clear of volume and transport controls.

Filtered Search grids derive their column count and card widths from the available content width and request artwork at that size. Filter chips use the shared horizontal chip container. Browse category sections use the shared horizontal shelf with overflow navigation instead of wrapping into multiple rows. Existing Browse section paging, regional availability checks and card actions are preserved.

About places the app version and “Your Spotify. Your way.” beside update and source actions, stacking actions below at narrow widths. It identifies SpotDesk as an unofficial Spotify client, explains its library/customization goal, retains the Spotifast attribution and adds technology and author credits.

The About-only release notes, keyboard shortcuts, diagnostics and license label are removed; repository license files and other shortcut/update entry points are unchanged.

## Installed folder migration

Windows and macOS installed paths omit the author namespace. The old SpotDesk configuration, state and cache trees are copied through staging directories before use, without overwriting existing destination trees. Original trees stay available for rollback.

The credential profile is recorded before copying state so system-store grants remain addressable at the new path. Instance locks and old logs are not copied. A copy failure removes newly migrated trees and falls back to the previous paths for that launch.

Existing portable folders and Linux paths are unchanged; application identifiers and credential service names remain unchanged.

Theme style metadata supports `accent_policy` values `user`, `theme`, and `artwork`. Locked policies hide the accent selector and reject preference-changing actions without rewriting saved user choices. Artwork-locked themes still generate their palette from the current cover.

Older metadata maps `allow_accent_override: false` to a theme lock and otherwise defaults to user choice. `allow_font_override: false` disables the font picker, rejects font actions, and temporarily uses theme typography while preserving the saved interface font. Policies are cached with validated styles and work in legacy companions and combined theme modes.

Background tinting remains independent.

## Opening Spotify links

Search submission, drag-and-drop, the command line and registered Spotify URL handlers normalize links before navigation. Supported content includes tracks, albums, artists, playlists, profiles, shows, episodes, audiobooks, chapters and prereleases, plus existing Jam and search links. Locale prefixes, legacy playlist owners and embed prefixes are normalized.

An oEmbed URL's `url` field and a Spotify Code image URL's embedded URI open the referenced content; SpotDesk does not scan image files or display the oEmbed JSON. Tracking fields are discarded.

`spotify.link` and `spotify.app.link` share URLs resolve asynchronously through the configured proxy with a 30-second timeout and at most ten redirects, restricted to Spotify share/web hosts. They can lead to any supported resource, not just a Jam. New navigation and account changes invalidate outstanding link responses; an old episode lookup or share redirect cannot replace the new page.

Ordinary song links open their album and select the song. Ordinary episode and chapter links open their parent show/book using metadata, so `/show/` and `/episode/` do not imply podcast content. Explicit `t` timestamps (non-negative seconds, including decimals, within the player's millisecond range) start the referenced track or episode/chapter at that position.

Playback still requires an available receiver and Spotify entitlement. Invalid timestamps are ignored.

Jam invites use the existing preview/join flow. Blend invitations and playlist links carrying a `pt` token open a confirmation naming the active account. No membership is changed merely by opening the link. Join uses SpotCore's `blends().invitation()`/`join()` or `playlists().join()` methods.

The Join button is disabled while the request runs; errors remain in the confirmation for retry. Success refreshes the library and invalidates cached playlist permissions before opening the playlist returned by Spotify. If a Blend response contains no playlist destination, membership still succeeds and the refreshed library remains available.

Invitation tokens stay in memory and are redacted from invitation Debug output; they are not added to settings or recent searches. Collaboration tokens survive normalization, wrapping and short-link redirects. Dismissing a pending confirmation or navigating elsewhere prevents its response from moving the current page; account changes reject old responses.

Requests time out after 30 seconds and are not automatically retried, since a timed-out join may already have succeeded. Shared lyric cards and Wrapped stories are not implemented as new social actions; if a link resolves to an ordinary supported resource, its page opens. Expired, inaccessible or unsupported destinations report an error.

Spotify-generated mixes use ordinary playlist navigation. Web links clicked in another app may still open the browser according to OS associations; SpotDesk does not register itself as the handler for every HTTP/HTTPS website.

## Adding another account

Add account opens a dimmed modal over the current app. The active SDK session, receiver, auth state and queue are retained. An independent SDK login-only browser profile verifies identity and obtains credentials; an HTTP session verifies the saved credentials again before a storage-only AccountManager saves the new profile.

No account switch or playback-engine launch occurs. Existing saved accounts are rejected rather than overwriting their credentials. Temporary login profiles are cleaned up, and cancellation signals only the isolated task.

Account added offers Keep listening or Switch now. Switch now first explains that switching stops current playback, then uses the existing account-switching path only after confirmation. Late callbacks are scoped to the modal request and cannot replace the active session or reopen a dismissed modal.

## First-time onboarding

First-time setup has four stages: Welcome/sign-in, playback, appearance and Ready. The optional `onboarding_step` setting records progress with backward-compatible serde defaults; existing installations without it keep their normal restoration flow. Secrets typed into login/key fields remain temporary memory, while verified credentials use the existing SDK store.

Back retains the connected account and saved choices. Finishing clears the pending step and opens the app without a Play command.

Playback checks run off the UI thread using SpotCore's Qt/browser/Widevine discovery helpers and Soloist platform support. The SDK selects the Web engine when Connect playback is requested; actual initialization supplies inline errors for missing runtimes or DRM requirements. Soloist is optional and needs Premium, a key and first-time pairing.

Its existing manager prepares the binary before connection and emits download-stage events. The SDK exposes no byte-progress callback, so the bar is explicitly indeterminate, with no invented percentage.

Appearance previews use existing theme mode, custom accent and zoom settings, including theme accent restrictions. Continue or Skip leads to Ready, which names the account and reports playback connection status. The final action is enabled only when playback is connected. Tests cover step persistence, retryable failure, Back controls and the absence of automatic playback commands.

## Shared playlist invitations

Blend confirmation reads invitation details before joining. When Spotify returns an inviter name, it appears below “Join a Blend”, followed by the acceptance explanation and the account being used.

Explicit membership information skips confirmation for an existing member and opens the returned playlist, or shows an already-joined message when no playlist destination is returned. Missing metadata does not establish membership. Failed joins recheck the invitation once, without retrying the join.

Collaborative playlist links need their `pt` invitation parameter. Quote the whole URL when launching from a shell, for example:

```sh
./spotdesk 'https://open.spotify.com/playlist/PLAYLIST_ID?si=TRACKING&pt=INVITATION_TOKEN'
```

Without quotes, shells interpret `&` as a command separator and SpotDesk receives only the ordinary playlist link. Such links open the playlist without a join dialog.

Explicit transfers to SpotDesk activate its owned playback backend before asking Spotify to transfer playback, matching local Play's readiness handling. Transfers still depend on Spotify accepting the receiver; switching from an official client remains a workaround if Spotify rejects that transfer.

A Smart Shuffle 403 disables further Smart Shuffle attempts for the current receiver until the receiver changes or the account reconnects. Changing tracks or contexts does not reset this rejection. Regular shuffle stays available; rejecting Smart Shuffle does not enable repeat. This handles Spotify's rejection without claiming that the rejected request has been fixed.

Playlist context menus establish their width before drawing Play and Shuffle play, so their hover backgrounds span the same width as the playlist options below.

Remote playback keeps known artist credits for the same track when a sparse Connect update omits them, including while following a Jam host. The collapsed library cover rail scrolls without a visible scrollbar.

Fullscreen lyrics has a separate temporary queue visibility state. Opening or closing that queue leaves the normal app sidebar unchanged. Its independent accent selector offers Default (black in light mode, white in dark mode), Theme, Custom colour and Album artwork. The app-wide Classic option remains green.

Jam membership reads and explicit lifecycle operations use the HTTP Social Connect endpoints even for browser-backed SDK sessions. Passive refresh never uses the browser’s session lifecycle service. Only an explicit Start action requests `current_or_new?activate=true`. Ended session IDs stay retired until the account session resets.

Jam lifecycle and queue ownership now live in the SDK’s typed `jam()` and `queues()` domains. The app retains optimistic UI state and rate-limit notices. SpotDesk pins the published SpotCore v0.1.11 GitHub tag for this integration.

Colour emoji use the installed system emoji font. No colour emoji font is bundled. The monochrome Noto face remains responsible for text layout and fallback glyphs.

The top bar shows an icon when playback is on another device. Hovering shows “Playing on {device}”; clicking opens the device picker.

Visible native sessions with active playback state recheck HTTP playback/volume every four seconds because the local socket may omit changes made by other clients. Idle and background polling keep their slower intervals. Volume reports update the local slider only for the matching owned receiver; sparse native pushes preserve the known level and do not acknowledge pending volume writes.

The pending SpotCore SDK fix routes all Social Connect helpers through direct services, including invitation helpers, and rejects unconfirmed passive owner-session placeholders. These SDK changes require a new published version; SpotDesk still pins v0.1.11.


## Personalized Home

### Requests and startup

- Home schedules one `home().feed_info` read for the selected view, using the system timezone and Spotify’s returned filter identifier. There is at most one Home feed read in flight.
- Music also refreshes stale followed-artist releases through the existing source. Home does not request separate rankings, Made for you/Top mixes sections or episodes for each saved podcast.
- Successful feeds and their timestamps are persisted separately per account and view. A cache is fresh for ten minutes. Restoring a fresh cache cancels a pending startup read; stale data waits until setup and playback restoration finish.
- Filter changes use their own cached content immediately. Replies update their owning cache and cannot replace a different selected view. Account resets advance request generations.
- Failed reads preserve existing cards. Retry scheduling uses `Retry-After` where supplied, otherwise bounded backoff. Navigation and refresh do not shorten an active cooldown.

### Selected rows

| View | Rows |
| --- | --- |
| Music | Discover, Made for the listener, Top mixes, Your playlists, Recommended stations, Popular radio, supported mood and Throwback rows, Jump back in, recent-listening recommendations, albums featuring liked songs, followed-artist new releases |
| Podcasts | Your shows, one Similar to your interests row, one Episodes you might like row, up to three listener-based recommendation rows, Shows you might like, one recent-episode More like row |
| Audiobooks | Discover, up to three More like rows, one Audiobooks for you row, author recommendations, up to three interest rows, Trending, Quick listens, Great first audiobooks, up to three listener-based rows, Listen before you watch, seasonal books, shared books and country-popular books |

Music is the default view. Optional controls sit beside the greeting and require both the existing account capability and a corresponding returned filter. No static country whitelist substitutes for Spotify’s account information. Browsing availability does not grant access to an individual book or included listening hours.

Curation currently recognizes the requested English section headings in the existing SDK data. New or translated headings need confirmed mappings; unknown rows are omitted. Related recommendations are combined within their selected family, deduplicated by card URI, and retain their source headings.

Single-card Music records are combined within a selected family before the minimum row size is applied; a family with fewer than two distinct items is omitted.

### Show all and artwork

Show all first opens the cards already returned for the selected row. Combined rows have a local grid and do not pretend to expose one Spotify pagination destination. A single-source row with a continuation cursor can request another page through `home().section`; an expansion failure remains inline and keeps the available cards visible.

Artwork requests are separate from feed requests and limited to four concurrent downloads. Source bytes are validated off the UI thread before being cached; invalid existing files are discarded. Failures have a thirty-second retry deadline, image-host rate limits pause queued downloads, and source eviction also forgets failed scaled copies.

If Home omits image URLs, background metadata reads recover missing covers for Music, Podcasts and Audiobooks. Reads run in batches of four, prioritizing the open grid and selected Home view, and continue through later shelves instead of stopping after a fixed feed-wide budget.

Each read has a ten-second timeout; transient failures retry at most three times per item and respect server cooldowns. Successful covers update every cached occurrence and the open Show all grid, while existing artwork is preserved. Cached feeds also receive this recovery after startup. Items whose metadata also lacks artwork keep their placeholder.

## History & Stats

History & Stats is available just above Keyboard shortcuts in the profile menu. Tabs align beside the title when space permits and move below it on narrow windows. Ranking period and Library-style liked-only controls share a toolbar with the existing expanding filter search and collection-style sort menu.

The active sort shows its direction in the menu; selecting it again reverses the order. There are no bulk play/queue/create-playlist buttons or advanced date fields. It reuses the Top Songs navigation destination; saved `top-songs` links remain readable and new navigation records use `stats`.

| View | Source | Controls |
| --- | --- | --- |
| Top songs | Spotify’s typed top-content request, existing ranking pagination | Period, song/artist/album search, liked-only, sorting in either direction |
| Top artists | SpotCore `users().top` for the selected period | Period, name search, rank or name sorting in either direction, artist navigation and playback |
| Recents | Spotify’s `spotify:list:recents:page` activity list | Server dates, expandable groups and paged loading |

Ranking numbers stay attached to the original Spotify position after filtering or sorting. These are affinity rankings, not account-wide counts. Recents preserves Spotify’s calendar dates, activity attributes and group identifiers across page boundaries. Duplicate occurrences remain separate.

Rows are grouped by their server date rather than invented play timestamps. Queue → Recent continues to use the existing listening-history records. Recents and credits requests run on the SDK runtime; request generations prevent stale responses from replacing a newer account or dialog.

Track credits use the SDK’s existing credits endpoint and group contributors by Spotify’s role groups.

## Horizontal wheel intent

All horizontal areas wrapped by the shared scroll helper use the same policy. Ordinary wheel input passes through to the vertical page until the pointer has rested within eight points for 450 ms and recent vertical scrolling has stopped. Native sideways input and Shift+wheel bypass that wait.

A gesture retains its direction and horizontal owner until it ends; non-overflowing rows and row boundaries leave unused wheel input to the parent. Keyboard arrows, shelf arrows, touch dragging and middle-click autoscroll keep their existing paths.

This policy applies on macOS as well as Linux and Windows; middle-click enablement retains its platform-specific behavior.

## SpotCore v0.2 integration

The app pins the published SpotCore v0.2.0 GitHub tag. SDK account policy now controls podcast/audiobook entry points; unknown audiobook support stays hidden instead of restoring an old positive cache flag. Country allowlists remain in the SDK. Feature restriction messages pass through to the UI, and transport errors remain separate.

Home artwork recovery uses the shared SDK resolver in the existing four-card background scheduler. The app still owns view priority, repainting, image textures and cache persistence. Queue selection uses a scoped SDK snapshot and exact occurrence identity.

Repeat, spoken playback, audiobook chapter selection, receiver readiness, quality reporting and chapter-marker extraction now use the SDK workflows. Existing account/target fences and optimistic queue display remain intact.

Managed and cookie sign-in use isolated SDK account authentication. Adding an account does not switch playback; the app retains cancellation and duplicate-account feedback. Existing saved accounts may have their credentials refreshed by successful reauthentication. The login window closes automatically after verified storage; users should not close it to signal success.

Affinity rankings, library playlist traversal, exact playlist-row removal and album statistics now use typed SDK operations. The migration keeps the current channel-based event architecture and does not redesign onboarding.

Some compatibility adapters remain deliberately: Spotify lyrics include an instrumental-without-lines case not accepted by the v0.2 parser; artist overview parsing also extracts upcoming releases not present in the typed statistics result.

Profile/social variants, pre-login share resolution, prerelease previews and stable snapshots for playlist insertion/reorder remain on their established paths until equivalent SDK coverage can preserve those behaviors without duplicate reads. These are follow-up migration work, not silently removed features.

Browse uses the SDK’s typed categories parser, including nested cards and alternate title formats. Empty results remain visible errors and parsing does not trigger a duplicate request. Browser bridge serialization and complete Spotify response fields are SDK responsibilities; the app does not reconstruct missing titles or artwork.

### Advertisement item actions

The playing ad has a disabled heart and cannot be dragged as a song. Its item menu exposes no song actions. Save, bulk-save, queue and playlist-add handlers reject advertisement items, including ads reported under track-shaped URIs. Other Library items remain editable while an ad plays. Existing ad transport restrictions remain in force.

## Native context replacement

Native track-list playback uses the SDK’s targeted Connect HTTP path. Context-only Play requests also resolve the owned local receiver and use `execute_on`, preserving the selected context, track/index and position. This compatibility route works with the pinned v0.2.0 SDK and avoids directing context changes to a hidden services browser.

HTTP failures are returned without issuing a second Soloist play command. Queue/Jam checks and repeat settings remain unchanged; this path does not clear the queue or reset repeat to recover playback.

Home quick-access tiles follow the selected Music, Podcasts or Audiobooks view. Spoken views use Spotify’s shortcut rows and own-show/saved-show data, deduplicated and gated by account availability, with no Music or Liked Songs fallback. Shortcut sections are not repeated as horizontal recommendation shelves.

Existing Made for You and Top Mixes data can fill a missing family independently of other personalized shelves; a partial feed does not suppress both fallbacks.
