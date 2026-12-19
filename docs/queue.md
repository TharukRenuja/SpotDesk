---
title: Queue contract
description: Understand queue order, editing controls and what SpotDesk restores.
nav_order: 8
---

# Queue contract

This page defines what the queue shows and what each action promises. The tests in `src/app.rs` enforce these rules, so a change to queue behaviour must update both.

## Structure

| In the queue | What it shows |
| --- | --- |
| **Playing next** | Songs you added yourself. These play first. |
| **Next up** | Songs or episodes that follow in the current playlist, album, artist, radio or show. |
| **Playing from** | The playback source. Select it to open its page when available. |

Each visible copy of a song is a separate queue entry. Ads and hidden continuation rows stay out of the upcoming list.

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

- **Clear queue** removes the shown upcoming rows while keeping the current song. It requires the active receiver and occurrence IDs reported by Spotify.
- Right-click a row to remove that occurrence. Other copies stay.
- Drag a row within **Playing next** to reorder it, or drop a song from another view at a position there. Availability follows the active receiver, occurrence IDs and Jam permissions.
- Drop onto a header or empty space to append instead. Rows in **Next up** can be edited only when Spotify supplies editable occurrence IDs.
- A drop that loses its mouse-release event is cleared on the next idle frame, so scrolling keeps working.

## Availability

Controls follow the **active playback device**, including compatible remote devices.

| Action | What it needs |
| --- | --- |
| **Add to queue** | A device that accepts ordinary queue additions. |
| **Insert, remove, reorder or clear** | An editable queue and Spotify’s ID for each specific row. |
| **Edit a Jam queue as a guest** | The host’s permission. |

### What SpotDesk checks before clearing

1. Confirm the playback device and current song still match the queue you saw.
2. Resolve fresh IDs for the rows being cleared.
3. Check that those rows are gone before confirming success. New continuation rows can still appear.

## State and stale answers

**While Spotify confirms an edit**, SpotDesk shows the new order and ignores older reads. An error triggers a fresh read.

**One edit runs at a time.** Out-of-order responses are discarded. Switching accounts discards pending answers for the previous account.

## Persistence

Restarting SpotDesk with the last song restores the saved manual queue, playback position and mode.

- **Native restoration** checks the active receiver’s live queue before adding missing entries. It keeps existing rows and counts intentional duplicates separately.
- **If the receiver or current song changes**, restoration stops so old entries stay out of the new session.
- **If the playlist lost the last song**, SpotDesk resumes the song on its own at the saved position. The manual queue follows, then Spotify’s recommendations if **Autoplay** is on.

## What is not supported

- Editing a receiver whose queue scope or occurrence IDs are unavailable.
- Editing ads, hidden continuation rows, or rows without an occurrence ID inside **Next up**.
- Restoring a queue that Spotify has already replaced on the server. Spotify's current state wins once it is newer than the pending edit.
