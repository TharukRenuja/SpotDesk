# Queue contract

This page defines what the queue shows and what each action promises. The tests in `src/app.rs` enforce these rules, so a change to queue behaviour must update both.

## Structure

The queue is what plays next. It has two sections:

- **Playing next** holds songs the listener queued.
- **Next up** holds what follows in the playing playlist, album, artist, radio or show.

Songs in **Playing next** play before **Next up**. **Playing from** above them names the source and opens its page when clicked.

Ads and hidden continuation rows are never shown. Visible duplicates stay separate, because each one is a separate occurrence that will play.

## Adding songs

- **Add to queue** appends after the songs already queued and before the context rows.
- **Play next** inserts at the front of **Playing next**, in displayed order when several rows are selected.
- Queueing the same song twice creates two rows. A double-click counts once.
- Queueing an album adds its playable songs in album order. A failed album fetch adds nothing.
- On another device, a rate limit delays an addition instead of dropping it. Unsent songs stay behind the album, and a permanently rejected song is the only row removed.

## Playing

- When a song starts, its row leaves the queue, whichever way it started: it ended, Next was pressed, its queue row was clicked, or another device skipped to it. Other copies of the same song stay until their turn.
- **Next** removes the top row immediately, without waiting for Spotify.
- Playing a row from the queue skips to it. Rows above it are skipped and removed; rows below stay.
- Starting a playlist or album keeps the queued songs. Only **Next up** changes to the new context.
- **Play** on a collection starts at its first available song in the selected order. A double-click starts at that row.
- A sorted or filtered view plays its matching songs in displayed order. Those rows belong to **Next up**, not **Playing next**.

## Removing and reordering

- **Clear queue** empties **Playing next** and leaves **Next up** alone. It is available only while this computer is the player.
- Right-click a row to remove that occurrence. Other copies stay.
- Drag a row within **Playing next** to reorder it, or drop a song from another view at a position there. This is available only while this computer is the player, because no Spotify API can rewrite another device's queue in place.
- Drop onto a header or empty space to append instead. Dropping onto **Next up** is not a supported target.
- A drop that loses its mouse-release event is cleared on the next idle frame, so scrolling keeps working.

## Availability

Most queue edits target the active playback device:

| Action | This computer playing | Another device playing |
| --- | :---: | :---: |
| Add to queue | Yes | Yes |
| Play next | Yes | No |
| Remove a queued row | Yes | No |
| Reorder **Playing next** | Yes | No |
| Clear **Playing next** | Yes | No |
| Skip to a row | Yes | No |

The app checks the device again before writing, because the target can change between the click and the request. Clearing upcoming rows also requires the shown queue to match the current song. The runtime resolves fresh occurrence IDs on that receiver, refuses a changed current song and checks that the removed occurrences are gone before confirming success. Newly generated continuation rows are not repeatedly cleared.

## State and stale answers

The interface is optimistic. A change appears the moment it is made, and a late answer from Spotify must not undo it. The app holds the new order until Spotify confirms it, ignores reads that predate the edit, and refreshes after an error.

Only one queue edit runs at a time. A read that returns out of order is discarded, and an account switch discards the previous account's answer.

## Persistence

The manual queue is saved locally. Restarting the app with the last song restores the queued songs, the playlist position and the playback mode. Native restoration first reads the active receiver's live queue and matches saved manual entries by occurrence count, appending only missing copies. Existing server entries and intentional repeated songs are retained. A changed receiver or current song cancels that restoration rather than applying old entries to new playback. A song the playlist no longer contains plays on its own at its saved position, followed by the queued songs and, with Autoplay on, Spotify's recommendations.

## What is not supported

- Clearing every row in **Next up**. It is generated from the context, not stored as a list.
- Inserting at the front of another device's queue, removing rows from it, or reordering it.
- Editing ads, hidden continuation rows, or rows without an occurrence ID inside **Next up**.
- Restoring a queue that Spotify has already replaced on the server. Spotify's current state wins once it is newer than the pending edit.
