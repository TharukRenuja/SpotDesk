# Appearance

SpotDesk ships one interface with light and dark colours, several palettes, and a mini player that can wear classic skins. Everything here lives under **Settings → Appearance**.

## Colour mode

**Colour mode** has three choices:

- **Follow system** uses your desktop's light or dark appearance and changes with it. On Linux this comes from the desktop portal, and on Omarchy the current palette is used.
- **Light** and **Dark** keep one mode regardless of the desktop.

One theme carries both a light and a dark palette, so switching modes never changes the layout, only the colours.

## Themes

The theme picker lists the available palettes:

- **SpotDesk**, the app palette, separated from installed themes at the top of the picker.
- **Windows**, **macOS** and **macOS Settings**, each with light and dark modes.
- **Omarchy** and other local palettes when that integration is available.

Custom themes live in the themes folder, which **Open themes folder** opens. A theme is a JSON file with a `light` block, a `dark` block, or both. Each block lists the interface colours, and the file may also include a `style` block for shapes, spacing and font scaling. A `.theme` file uses the two-block form; a JSON file with `base` and `colors` describes a single mode.

The easiest way to start is to copy a file already in the folder and edit its hex values. A theme that cannot be read is skipped with a message, and the last working colours stay in place.

Omarchy uses the desktop palette’s own panel, selection, menu and shadow shades. An untouched copy of the original generated template is upgraded automatically; edited templates and other custom themes are preserved.

## Fonts

The font picker keeps **SpotDesk** at the top, separated from installed system fonts. Search filters the installed families, and each family previews its own typeface. Selecting a font previews it throughout the app. If a saved font is unavailable, SpotDesk falls back to its bundled font and shows that state. Font choice does not change icon fonts.

## Accent colour

**Accent colour** sets the highlight used by buttons, selections and sliders:

- **Theme**: the accent defined by the current palette.
- **Default green**: Spotify's green, whatever the theme says.
- **Custom colour**: a hex value such as `#1ed760`.
- **Album artwork**: a colour taken from the current cover, so the interface follows the music.

**Tint backgrounds with album art** is a separate option. It softly colours page headers and the player background, and works alongside any accent choice.

## Layout

- **Compact library sidebar** hides cover art in the sidebar and shows names only.
- **Compact track list** fits each track on one line without its cover.
- **Interface zoom** scales the whole window.
- **Custom title bar** draws SpotDesk's own title bar on Windows and Linux.
- **Frame rate** caps how often the interface redraws, which saves power on laptops.

## Mini player skins

The mini player is a separate compact window. Open it with **Ctrl+M** (**Cmd+Shift+M** on macOS), the shrink button, or **Switch to it** in Settings. Only one player window is open at a time.

SpotDesk has a default skin in the classic Winamp layout and ships two more of its own, **Spotifast Tall** and **Spotifast Wide**, both listed in Settings. It can also wear:

- Winamp 2 skins (`.wsz`), from the [Winamp Skin Museum](https://skins.webamp.org).
- Windows Media Player skins (`.wmz`), from the [Internet Archive collection](https://archive.org/details/windowsmediaplayerskinscollection).
- An unpacked Winamp skin folder.

Drop a skin file on either window to install and wear it, or use **Skins folder** in Settings to open the folder directly. Installed skins appear as cards with a preview. **Random** picks a different skin each time the mini player opens, never the same one twice in a row.

The mini player can be resized from 1x to 4x, kept above other windows, rolled up to its title bar, and opened with its playlist. On Wayland the desktop decides where windows appear, so a saved position may be ignored.

## What skins do not do

Skins draw their own playlist and controls, and SpotDesk keeps those controls working. A skin can also contain legacy equalizer, balance and visualization panels. Its ten-band EQ and balance controls do not configure the Native receiver. Use the supported receiver equalizer in Settings → Playback & Storage instead. Experimental visualizers and MilkDrop are separate from the standard release; they are not a promise that Spotify audio is available to a skin.

SpotDesk does not play local audio files and does not capture Spotify's audio output for visualization.

Winamp playlist text uses font shaping and bidirectional layout, so Arabic letters join and mixed Arabic or Hebrew titles appear in reading order. Right-to-left titles align to the right of the title area; durations keep their existing position. Windows skin windows use the shared windowing fix that removes the rectangular shadow around transparent skins.
