---
title: Queue implementation reference
description: What the queue shows, what Add to queue does, and what the app promises about both.
nav_order: 2
---

# Queue implementation reference

Details on how SpotDesk reads, reconciles and edits Spotify queues. For the shorter overview, see [Queue contract](../queue.md).

## Queue and Jam layout

Active Jam details and controls appear above the queue in both the regular sidebar and fullscreen lyrics. They use the queue's normal content insets. Joining registers SpotDesk's own receiver ID, rather than a different active Connect device, and verifies membership in the invitation's current session.

Opening Invite fetches Spotify's short link even if a full session URL is already available as a fallback. The arrow expands or collapses the Jam card. Its X hides the entire card; selecting participants or Invite opens it again. Smaller avatars and names share a centered row.

Host-only Remove buttons use text without an icon and share the member row's vertical centre, including with themed button padding. End and Leave stay unfilled with neutral text and borders, highlighting both in the danger colour on hover. The Jam card keeps a small gap before Playing from. The Recent tab shows listening history only.

Ads never appear in upcoming queue entries or Recent history, including ads stored by older versions. While an ad plays, its Now playing row and player bar show “Ads by Spotify”; playback controls are disabled until normal playback returns.

The queue is the list of what plays next. It has two parts. On top, under **Playing next**, are the songs you queued yourself. Below them, under **Next up**, are the songs that come next in whatever playlist or album is playing. Your songs always play first.

Above both, **Playing from** names where the playing song came from: the playlist, album, artist, or podcast, which opens when clicked, Liked Songs, or a radio named after the song, playlist, album, or artist it is based on, which opens the radio's page. The line shows only while a song is playing from somewhere Spotify reports.

## Refresh and rate limits

**Refresh cadence.** SpotCore queue notifications schedule a debounced HTTP refresh without reopening the panel. Track changes and completed queue writes also refresh it. While the queue is visible it refreshes every second after the previous read finishes, or every ten seconds for a Jam guest.

Notifications schedule a 150 ms recheck; guest refresh bursts are coalesced to at most one read every three seconds. Only one read runs at a time, with extra refresh requests coalesced into a follow-up read.

**Rate limits.** Jam status and guest queue reads share the SDK’s five-second membership cache and serialize their network work. A 429 pauses both refresh paths, honoring Retry-After when supplied. Without it, cooldowns increase from 15 seconds to five minutes, with a small random delay.

The last queue stays visible, one notification explains the cooldown without repeating on each retry, and refresh resumes automatically. Account changes discard the cache and cooldown. Explicit writes invalidate cached membership and are never automatically repeated after a 429.

**Manual insertion.** Manual-section insertion replaces that section in one HTTP command instead of clearing and re-adding each song. Existing row identities and the context section are preserved. Direct SDK checks verified guest add, exact removal and reorder without duplicate occurrences, with the order restored afterwards and playback unchanged.

## Jam handoffs and snapshot validation

**Session boundaries.** Queue reads are fenced by account, playback target, receiver identity and guest Jam session. A session handoff retires in-flight reads, edit acknowledgements and optimistic edit holds. Guest queue snapshots do not overwrite the account's own saved manual queue.

**Host receiver.** Guest playback controls use the host receiver named by the Jam session, even when it is absent from the guest's Connect device list. Device discovery supplies a fallback only when the session omits the receiver ID. While joined, the private manual queue is retained for session persistence.

Leaving requests fresh device, playback and queue state without clearing the Jam queue, restoring an older manual queue or switching devices. Spotify decides what continues playing. The same boundary applies when a host ends the Jam or removes a guest.

**Snapshot validation.** Private receiver reads verify the active device before and after fetching the snapshot. A guest listening on the host instead verifies membership in the same active Jam before and after the shared queue read. The host need not appear as that guest's own active Connect receiver.

Shared snapshots retain Spotify's manual/context split and per-occurrence contributor IDs; contributor avatars match both bare account IDs and `spotify:user:` URIs. An old private player track cannot reject a fresh host queue.

**Recovery.** With no matching active receiver yet, the saved or last displayed queue remains a preview and refresh retries quietly. A transient read failure also keeps an already displayed queue and schedules another read. Starting a new playback context also releases any old in-flight queue read and retires its edit replies, so a slow former read cannot prevent the first new queue fetch.

## Starting playback in a collection

Sorted and filtered views play as ordered context pages through SpotCore. Their remaining songs belong to Next up, not the manual Playing next section. Older versions incorrectly appended those remaining songs to Spotify's manual queue; existing entries from that behavior need to be removed once, since they cannot be distinguished reliably from items the user added deliberately.

Starting a different collection immediately retires the previous context's rows while retaining the manual queue. Queue reads carry the playing context identity, so an answer from the previous collection is held during the short confirmation window.

The hold is bounded: if the optimistic context is never confirmed, Spotify's actual state can recover the queue instead of being rejected forever. Reads run independently of native event consumption and return order before network artwork enrichment.

## Clearing, removing and reordering

A single **Clear queue** text button sits beside the first upcoming heading: **Playing next** when manual entries exist, otherwise **Next up**. It is hidden when nothing is upcoming. It removes the exact manual and context occurrences visible when clicked in one SDK batch, retaining the current song.

New entries added by Spotify or another client after the click are preserved. Clearing requires an active receiver, exact occurrence identities and no pending queue writes. A guest following the host can clear when the host permits queue edits. Other states keep the button visible with an explanation while disabled.

Spotify can supply new continuation or Autoplay entries after the snapshot; clearing does not change Autoplay or delete the source playlist. Failed edits release their optimistic holds so the next valid Spotify snapshot can restore the actual queue.

Queue writes wait briefly for a complete editable Connect state and otherwise fail without inventing missing playback history or retrying an uncertain write.

Right-click an upcoming row to remove it, or drag it to another position. Rows with Spotify occurrence IDs can move within or between **Playing next** and **Next up**. Dropping into Playing next makes the row manually queued; dropping into Next up restores context membership.

These edits use HTTP services for the active playback receiver, including when Soloist is selected but another device is playing. A Jam guest following the host can edit when the host permits playback changes. Shared moves carry the Jam session ID, host receiver and exact occurrence IDs; a changed session or receiver rejects the move without appending a copy.

Ads and hidden continuation rows cannot be edited. Rows without an editable occurrence ID do not accept context-row drops; use a header or spare space to append instead. Tracks dragged from browsing views can be inserted at the highlighted slot in either section, including multiple selected tracks.

Context insertion uses exact receiver and occurrence anchors in one HTTP write, retaining hidden continuation rows. Header and spare-space drops add to the end of Playing next. Rows without usable occurrence identities support ordinary append drops.

If a drag loses its mouse-release event, the next idle pointer frame clears its capture so scrolling remains available. Normal release frames retain the payload until drop targets have handled it.

Legacy rows without occurrence IDs retain manual-section editing only. **Save as a playlist** saves the current song and upcoming queue through SpotCore's playlist services. A partial creation failure asks you to check the library before retrying.

Web playback queue edits identify the local Web receiver from Connect's device list, since player updates can omit its device ID. They do not fall back to editing another active device's queue when that receiver cannot be identified.

Sparse podcast and audiobook-chapter rows request spoken-audio metadata separately from opening a show page. The queue and browsing views share a bounded episode cache. Enrichment fills every occurrence of a URI without removing duplicates or changing queue order. Failed metadata reads retry after thirty seconds.

Manual queue replacements report completion; a failed write shows an error and refreshes Spotify's queue without retaining a temporary successful-looking row.

These are the rules the app follows. The queue tests in `src/app.rs` check every one of them.

HTTP queue reads omit Spotify's delimiter markers and rows explicitly marked `metadata.hidden`. These can describe later context iterations rather than playable upcoming occurrences. Visible duplicates remain separate, and queue writes preserve the hidden continuation state supplied by Spotify.

Starting and resuming are separate actions. With Shuffle off, a playlist's **Play** button starts at its first available song in the selected order. Double-clicking a row starts there, including with Shuffle on. **Play** in the player bar resumes the current song at its paused position.

Since 0.10.0, the Shuffle button on a collection page changes the global playback mode without starting that collection. It can be selected before a playback device is active; the next **Play** uses the selection. While another collection plays, toggling Shuffle changes that playback's mode without switching to the page's collection. The queue then reflects the new play order.

Since 0.8.0, starting a playlist in its original order explicitly names its first available song from the loaded prefix. If that prefix is not loaded, it requests playlist position zero. A page loaded from the middle never becomes the beginning. This keeps the full Spotify playlist context; the app does not replace it with a shortened list of loaded songs.

A request waiting for local playback to reconnect keeps the song chosen at the click.

Sorted and filtered views omit unavailable songs, and local files the local files folder does not hold, from their playback requests. The displayed rows keep their positions, and selecting a repeated song starts that occurrence.

In a playlist's original order, a song that appears more than once among the loaded rows starts at the chosen copy's playlist position, provided the rows load from the beginning and no missing or local entry comes before it; otherwise it starts by name, which plays the first copy.

A song started from a row marks only that row as playing and loading; other copies in the same list look like ordinary rows until another song plays. Another playlist that also holds the playing song shows it as an ordinary row, since the song is not playing from there.

A filtered playlist or Liked Songs view plays its matching songs in displayed order, including duplicates. An empty or entirely unplayable view disables Play instead of starting the unfiltered context.

Since 0.9.0, starting another song on this computer keeps the selected Repeat mode, with Shuffle on or off. Loading a playlist no longer silently disables repeat in the playback engine.

Since 0.9.0, silencing the old song during a local track change keeps the decoder paced while the replacement loads. Cached audio no longer races to the end and causes an unwanted extra skip during that handoff.

Since 0.9.0, an unexpected local playback disconnect retains the engine's in-memory playback state before closing the session. Reconnection restores the same song and position, paused or playing, with its playlist context, exact shuffle order, manually queued songs (including duplicates), repeat settings, and pending context pages.

This also works when the current song came from the manual queue rather than the playlist. Playback started on the replacement engine takes precedence over recovery.

Since 0.9.0, switching from another Connect device back to this computer transfers that device's current song, position, and queue, including manually queued copies. A paused session stays paused. The handoff itself does not consume a queue row or restore an older queue saved on this computer.

1. **The list shows the play order.** The top row plays next, followed by the rows below it.

2. **Add to queue adds a song to your part of the queue.** It goes after the songs you queued earlier and before the playlist's songs. Queue the same song twice and it plays twice. A double-click only counts once.

   **Play next** puts a song, or a selection of songs in displayed order, at the front of **Playing next**, before the songs already queued. It leaves the current song playing and keeps repeated songs as separate entries. Right-click a song or selection to find it beside **Add to queue**. It is enabled only while this computer is the active player, including when paused. Spotify does not let SpotDesk insert at the front of another device's queue.

   A local file from a playlist queues like any other song, but only while this computer is the active player and the local files folder holds it: Spotify's queue refuses local files, so this computer's player queues them itself. Otherwise **Add to queue** and **Play next** are disabled for it, and a selection queues its other songs.

   Since 0.9.0, an album's **Add to queue** adds its playable songs in album order, including repeated songs. This also works for singles and EPs. A fully loaded album appears immediately. Otherwise, a loading notice appears while all its track pages are fetched, then its songs are appended together after the songs already queued. A failed fetch adds no partial album. Clear queue and sign-out cancel an album still being fetched; changing playback devices asks you to add it again on the new device.

   On another device, a rate limit delays additions instead of dropping them. SpotDesk retries automatically after Spotify's requested wait and keeps later songs behind the album. Pending rows retain their known titles and durations. If Spotify permanently rejects an addition, only the rejected song and any unsent remainder of its album disappear; accepted songs stay.

3. **When a song starts, its row leaves the queue.** It doesn't matter how it started: the song before it ended, you pressed Next, you clicked its queue row, or another device skipped to it. Only that occurrence leaves: another copy you queued remains until its own turn.

4. **Next removes the top row right away.** The app doesn't wait for Spotify to confirm it.

5. **Playing a row from the queue skips to it.** The rows above it are skipped and removed, as if you had pressed Next down to it. The rows below it stay, and the playlist keeps going afterwards.

6. **Starting a playlist or album keeps your songs.** The rows underneath change to the new collection; your songs stay under **Playing next** and play before the collection continues. If you queue an album and then start it from the Library, its first song plays now and the separately queued album still follows. **Clear queue** removes the currently displayed manual copies and context rows while keeping the playing song.

7. **Clear removes both upcoming sections.** The text button appears beside whichever upcoming section comes first, and keeps the current song playing. It only operates on the active SpotDesk receiver with validated occurrence identities. It is disabled while queue writes are pending or playback belongs to another receiver.

8. **Changes appear immediately.** SpotDesk updates the queue before Spotify confirms the change. For local playback, it updates its own player directly. Toggling shuffle rechecks the queue so the new playback order appears promptly without waiting for the song to finish.

9. **Closing the app keeps the queue.** SpotDesk saves it locally. When you resume the last song, it restores your queued songs and playlist position, and the playlist carries on after that song, even when it was paused or playing from a sorted view when you closed the app.

   A song the playlist no longer holds, such as a recommendation that followed its end, plays on its own at its saved position, followed by your queued songs and, with Autoplay on, Spotify's recommendations for that song.

10. **Old answers from Spotify are ignored.** Queue responses can be a few seconds late. SpotDesk ignores stale responses and asks again. Your changes stay visible while it waits for confirmation.

Since 0.8.0, selecting several playlist rows and choosing **Add to queue** preserves repeated occurrences in their selected order. For example, selecting B, C, B adds all three rows. A repeated click still counts once, and the notification reports only the rows actually added.

11. **Dragging follows the exact occurrence.** The row's URI and UID are resolved again when dropping, so a refresh that shifts row indices does not select a different copy. The SDK adapter verifies the receiver and refreshes the source and destination identities before writing. A pre-write stale-row rejection permits one fresh check and retry; absent or ambiguous rows stop with a readable refresh message. HTTP failures with an uncertain outcome are not automatically repeated. Legacy engine rows without UIDs retain their existing manual-only reorder path.

12. **Removing one song preserves other copies.** Identified rows can be removed from either upcoming section on the active SpotDesk receiver. Only the chosen UID is removed. Legacy rows without UIDs retain the manual-section fallback.

Selecting a live queue row sends one occurrence-targeted SDK skip using Spotify’s URI and UID, rather than a burst of Next commands. The adapter checks a fresh queue snapshot first and rejects a shifted or unidentified occurrence instead of playing a different row. HTTP occurrence-targeted skips need live verification.

Jam manual rows retain Spotify’s per-occurrence `added_by_username` metadata. The compact queue matches it to the active Jam member list and shows that member’s avatar before the duration. Repeated songs retain separate attribution. Context rows do not inherit playlist contributor metadata, and missing queue attribution never falls back to guessing the host or a playlist owner.

Occurrence-based edits send the row's URI and Spotify UID, never just its title or URI. The chosen device is checked again before writing. The UI holds the new order while Spotify catches up, rejects pre-edit reads and refreshes after errors. Only one occurrence edit is in flight at a time. Account switches discard its late response.

These expanded context edits have focused local regression checks; Spotify and native-player interaction still needs live verification.

On guest exit, known manually queued Jam occurrences are retired only after this SpotDesk receiver becomes active again. Cleanup intersects exact old identities with the fresh manual section, leaving consumed rows, new personal entries, new context rows and the former host's receiver alone.

The private manual queue is then restored using the existing receiver queue replacement. Cleanup failures retain their identities for a later retry. Read failures retain an existing display, report the first failure and retry without repeating the same toast every poll.

While following a guest Jam, session persistence keeps the suspended private manual queue rather than the Jam's rows. Guest display rows are not saved as a personal queue preview. This uses the existing session-file fields, without a format change.

After Spotify acknowledges End, SpotDesk retires that Jam session ID for the account session. Lagging membership and invitation reads cannot reopen it. A new Jam with a different ID is still discovered normally. A failed End leaves the current Jam visible and reports the failure.

Starting or joining a Jam opens Queue in place of Friends Activity or Lyrics, keeping one normal right-hand panel visible.

The Jam invite card uses a compact Copy link button aligned with its heading. The Participants card has a top-right Close button that collapses its details.

Manual queue rows identified by Spotify’s `provider: queue` remain in Playing next even when the optional `is_queued` metadata is absent. Queue-origin drags retain their origin while edits are disabled, so dropping one cannot add a copy.

Guest volume controls stay disabled while following the host unless the Jam explicitly enables participant volume changes. Listening on this computer keeps its own volume controls. Sparse playback updates retain the SDK snapshot duration so the player progress bar has a usable total.

A Free guest following the host can add songs and use the shared queue and permitted host controls. Other playback destinations are greyed out with “Leave the Jam to choose another playback device.” Starting a separate playlist, album or track is blocked before changing the displayed playback or queue, with an explanation to add tracks or leave the Jam.

These guards do not change host behavior or apply to Premium guests or guests listening on their own device.

When the host disables playback changes, guests following the host do not see hover Play controls on rows, cards or library covers. Page Play/Shuffle controls and playback menu entries are disabled, including shared queue playback and edits. Browsing, row selection, liking, saving and Add to queue remain available. Restoring the host permission restores eligible controls; the Free-guest restrictions still apply separately.

In native mode, HTTP queue reads are fenced by the reported active receiver rather than the destination selected for future playback commands. A cached Soloist track cannot reject another receiver’s queue or override its displayed playback position. Queue reads never transfer playback or activate Soloist.
