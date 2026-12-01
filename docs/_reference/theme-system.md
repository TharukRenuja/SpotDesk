---
title: Creating a SpotDesk theme
description: Create, load and troubleshoot themes, with a complete colour and style reference.
---

## Create your first theme

1. Open **Settings → Appearance** and click the folder icon beside the theme
   dropdown. This opens the themes folder used by this copy of SpotDesk.
2. Copy a bundled theme under a new name, or save the example below as
   `My Theme.json` directly in that folder. Avoid editing bundled originals if
   you want to keep them available as references.
3. Edit the file in a text editor, save it, then run `spotdesk reload-themes`
   against the running app (or restart SpotDesk).
4. Select **My Theme** in Appearance. Choose **Theme** as the accent source
   when checking your theme's original colours.

Theme names come from filenames, without their extension. Files must contain
strict JSON: double-quoted keys and strings, no comments or trailing commas.
Use lowercase `.json`, `.style` and `.theme` extensions. Put files directly in
the themes folder, not in a nested folder.

```json
{
  "base": "dark",
  "colors": {
    "window": "#141820",
    "panel": "#1B2130",
    "text": "#F4F6FA",
    "secondary": "#B5BED0",
    "accent": "#A995FF",
    "accent_hover": "#BEAEFF",
    "on_accent": "#171224"
  }
}
```

This is a complete, minimal theme. Omitted colours inherit SpotDesk's built-in
`dark` palette. Set `base` to `light` for its light palette; omitting `base`
means `dark`. An omitted `colors` object is also valid. Only `base` and `colors`
are accepted at the top level of a `.json` palette.

### Folder locations

The folder button is authoritative, especially for portable or sandboxed copies.
For a normal installation the themes directory is:

| Platform | Location |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/spotdesk/themes`, normally `~/.config/spotdesk/themes` |
| Windows | `%APPDATA%\SpotDesk\config\themes` |
| macOS | `~/Library/Application Support/SpotDesk/themes` |
| Portable Windows | `spotdesk-data/config/themes` beside the executable |

Windows and macOS installations copy the previous author-qualified folders into
these locations on upgrade, preserving the old copies and credential profile.
Existing destination folders are not overwritten. A failed migration reports a
warning and uses the previous folders for that run. Linux paths, app identifiers
and existing portable profiles are unchanged.

### Bundled themes and fallback

SpotDesk embeds its bundled presets into the executable and installs editable
copies without overwriting existing files. Windows, macOS and macOS Settings
presets include combined light/dark variants; Spotify is a single dark palette.
Shared FastFrame presets and Linux Omarchy integration may provide additional
choices. Keep your own filename when distributing a modified preset.

SpotDesk's default Light and Dark palettes are defined in code. They do not
require a themes folder or a Mini Player skins folder. A selected custom theme
can retain its last accepted cached appearance when its file is missing; this
is different from falling back to the built-in palette. Select the built-in
Light or Dark choice to return to the defaults explicitly.

### One file with light and dark modes

Use `My Theme.theme` for a theme that supports both appearances:

```json
{
  "style": { "button_radius": 6, "font_scale": 1 },
  "light": {
    "colors": { "accent": "#6940B0", "on_accent": "#FFFFFF" }
  },
  "dark": {
    "colors": { "accent": "#BDA0FF", "on_accent": "#171224" },
    "style": { "button_radius": 8 }
  }
}
```

The top-level keys are `light`, `dark` and optional `style`. At least one mode
is required. Each mode accepts `colors` and optional `style`; omit `base`
because the mode determines it. Missing colours inherit that mode's built-in
palette. If only one mode exists, it is used for either appearance.

A mode's `style` replaces the shared style object, rather than merging fields
with it. Its omitted fields use normal style defaults. A `.style` companion is
not applied to a `.theme` file. Use the Appearance light/dark mode controls to
choose an appearance or follow the system. Separate legacy `.json` palettes can
also be assigned to Follow system's light/dark slots.

## Colour file reference

Values accept `#RRGGBB` or `#RRGGBBAA`; the final byte is alpha (`00` transparent,
`FF` opaque). Short hex, named colours and `rgb(...)` are unsupported. Unknown
colour names and top-level keys are errors. All colour keys are optional.

The semantic-role table below covers action and status colours. These are the
remaining surface and text keys:

| Key | Effect | When omitted |
| --- | --- | --- |
| `window` | Main window background | Base palette |
| `panel` | Panel background | Base palette |
| `surface` | Raised/interactive surface | Base palette |
| `surface_hover` | Hovered surface | Base palette |
| `surface_active` | Active surface | Base palette |
| `outline` | Borders and separators | Base palette |
| `text` | Main text | Base palette |
| `secondary` | Supporting text | Base palette |
| `dim` | Subdued text | Base palette |
| `overlay` | Menus, dialogs and tooltips | Base palette; derived from an explicitly changed `window` when omitted |
| `shadow` | Shadow colour and opacity | Base palette |
| `tint` | Header wash; alpha controls strength | Transparent |
| `player_bar` | Explicit bottom player background | Existing panel/tint behaviour |

## Current styling inventory

SpotDesk's main interface uses egui. Palette files customize colours; matching
`.style` companions customize shared control geometry and typography. Themes do
not run widget code. This inventory covers the main interface; inherited
mini-player skins have their own rendering and asset formats.

| Area | Existing mechanism | Theme-file support |
| --- | --- | --- |
| Surfaces | `window`, `panel`, `surface`, `surface_hover`, `surface_active`, `overlay` | Colours |
| Text | `text`, `secondary`, `dim` | Colours |
| Selection and playback state | `accent`, `accent_hover`, `on_accent` | Colours |
| Status | `warning`, `danger`, plus semantic overrides below | Colours |
| Borders and depth | `outline`, `shadow` | Colours, border/focus widths and popup shadow blur; offsets remain fixed |
| Artwork wash | `tint`, album-art-derived background colours | Colour and tint opacity; artwork remains content |
| Player background | Optional `player_bar` | Colour; omitted values keep the existing behaviour |
| Typography | Shared regular, medium, semibold and bold helpers; bundled fonts and language/emoji fallbacks | Shared font scaling and bundled proportional/monospace selection; custom font files and weight remapping remain unsupported |
| Icons | Shared `Icon` enum, bundled Lucide and app SVGs, shared paint helpers | Tint follows the control's role; menu/chip icon size is configurable; asset replacement remains unsupported |
| Buttons | Shared icon, circular, pill, outlined and soft/chip controls; some native egui buttons | Semantic colours and shared button/chip padding and radius |
| Menus, dialogs and tooltips | Shared overlay frame and egui visual style | Surface, text, border, warning and error colours |
| Tables and lists | Shared track rows, selected chips and current-playing markers | Existing text/surface/accent roles; density remains a user setting |
| Progress and loading | Playback progress, switch state, spinners and keyboard focus | Accent/focus and foreground roles; animation timing stays in code |
| Inputs | Shared search/filter, text-entry and switch widgets; egui dropdowns/sliders | Semantic colours, native control padding/radius and search radius |
| Geometry | Shared radius, row-height, player-height and panel-width constants, plus local dimensions | Shared controls use style metrics; page-specific dimensions remain in code |
| Layout | Fixed application shell, resizable sidebars, category chips, fullscreen lyrics | No theme-defined arrangements or split right sidebar yet |
| Motion | Spinners, hover/selection animation, theme transition and lyric following | Not configurable by themes |
| Mini player | Inherited Winamp/WMP skins and their assets | Separate skin system, not the main theme format |

Shared geometry currently includes 8/4-point corner radii, 56/48/36-point track
rows, an 88-point player bar and a 280-point minimum right panel. Individual
components still contain their own sizes, font sizes and spacing. Style
companions cover shared controls first. Track-row heights, page-specific
spacing, artwork dimensions and sidebar layout still use their existing sizing.

## Semantic colour roles

Use a colour for what a control does, rather than choosing a literal green, blue,
red or white in a view. Existing palette names remain supported.

| Role | Use | Default when omitted |
| --- | --- | --- |
| `accent` | Selected navigation, saved/playing state, enabled switches, active progress | Base theme |
| `accent_hover` | Hovered accent controls | Base theme |
| `on_accent` | Foreground on an accent surface | Base theme |
| `primary` | Main action: play, sign in, save or continue | `accent` |
| `primary_hover` | Hovered primary action | `accent_hover` for legacy themes; derived from an explicit primary colour otherwise |
| `primary_pressed` | Pressed primary pill button | Resolved `primary_hover` |
| `on_primary` | Text/icon on a primary action | `on_accent` |
| `success` | Confirmed successful/connected status | `accent` |
| `info` | Informational notification, offline indicator, listening indicator | Existing blue status colour |
| `warning` | Attention or caution | Base theme; `warn` is also accepted |
| `danger` | Errors and destructive controls | Base theme |
| `focus` | Keyboard focus outline | `accent` |
| `control_knob` | Switch thumb | White |
| `on_image` | Text/icons placed over darkened artwork | White |
| `artwork_background` | Fullscreen artwork/lyrics fallback background | Original dark background |

`primary` is distinct from `accent`: a purple action button need not make the
currently playing track purple. A success indication is distinct from both.
Use `warning` consistently; do not specify both it and its `warn` alias.
When overriding a filled surface, choose a readable foreground (`on_primary` or
`on_accent`) with it. Palette validation checks colour syntax, not contrast.

Primary pill buttons resolve normal, hover and pressed roles. Circular play
buttons retain their existing hover geometry and use primary/hover colours.
Switches retain accent for enabled state. Neutral transport buttons retain the
text/window roles, and navigation chips retain their neutral selected appearance. Native egui errors and warnings follow
`danger` and `warning`. Disabled controls continue using the existing opacity
behaviour; style companions configure shared geometry without changing action behaviour.

Destructive account/key confirmations use danger outlines. Information toasts use
an information icon and `info`; being informational does not imply success.

Fullscreen lyrics keep a dark artwork surface for contrast while inheriting the
selected theme's action, status, focus, accent and artwork-foreground roles.

## Example

```json
{
  "base": "dark",
  "colors": {
    "accent": "#1ED760",
    "primary": "#9C80FF",
    "primary_hover": "#B09AFF",
    "primary_pressed": "#896BE8",
    "on_primary": "#101014",
    "success": "#5ACB86",
    "info": "#79AEFF",
    "warning": "#F2B85C",
    "danger": "#F5717F",
    "focus": "#FFCF66",
    "control_knob": "#FFFFFF"
  }
}
```

Put the file in the existing themes directory and select it normally. Existing
reload behaviour also applies. No executable code or new network access is
introduced. Palette caches accept missing new fields and preserve explicit role
overrides when saved.

## Deliberate exceptions

Not every literal colour is interface styling:

- Album/playlist covers, avatars, category colours returned by Spotify and
  artwork-derived gradients preserve content identity. Category text derives
  black/white contrast from the returned background.
- A white image tint means “draw the original texture”, not white UI text.
- QR codes keep black modules on white for reliable scanning.
- Liked Songs/Your Episodes artwork and app logos remain branded assets.
- Artwork scrims, shadows and backdrop dimming use contrast/opacity operations.
- Mini-player skins, visualizer colours and imported skin text preserve their
  own formats and content.
- Test fixture colours are assertions, not production style decisions.

Do not replace these with `accent` indiscriminately. Custom font/icon assets, remaining page-specific geometry and split layouts
are separate changes. Layout should remain a
user preference rather than an unexpected side effect of choosing a colour theme.


## Geometry and typography companions

For a `.json` palette, the shared reader accepts only `base` and `colors`.
Put style overrides in a JSON companion with the same name and a `.style` extension: `Nord.json` and `Nord.style`.
Do not add geometry fields to the colour JSON file.

For a compact, less rounded appearance, `Nord.style` could contain:

```json
{
  "button_radius": 6,
  "button_padding": [12, 6],
  "chip_radius": 10,
  "chip_padding": [10, 4],
  "input_radius": 4,
  "search_radius": 17,
  "control_padding": [8, 5],
  "menu_radius": 6,
  "menu_padding": 4,
  "menu_item_radius": 3,
  "menu_item_padding": [10, 5],
  "menu_item_height": 30,
  "dialog_radius": 8,
  "dialog_padding": 20,
  "border_width": 1,
  "focus_width": 2,
  "shadow_blur": 14,
  "icon_size": 16,
  "font_scale": 1,
  "monospace": false
}
```

All fields are optional. Padding arrays are `[horizontal, vertical]` in logical
points. Omitted button/chip radii retain the existing pill shape. Search fields use their own `search_radius`; omitting it keeps rounded ends,
independent of the regular input/dropdown radius. Omitted input,
dialog and shadow overrides retain each shared component's original defaults.
`icon_size` controls menu icons and scales shared chip icons; it does not resize
artwork, playback discs, title-bar controls or replace SVG assets.

`font_scale` changes text using the shared font helpers and native egui text styles.
`monospace` selects the already bundled monospace family instead of the normal
weighted proportional families. No font file is downloaded or loaded from a theme.
The default weights remain regular/medium/semibold/bold. Text that belongs to an
imported mini-player skin retains that skin's font rendering.

Font scale is limited to 0.8–1.25, icon size to 12–24 points, menu minimum row
height to 24–56 points and padding to 0–24 points (dialog padding up to 40).
Border width is 0–4 points; focus width is 1–4 points so themes cannot erase the
keyboard focus outline. Shadow blur is at most 64. Unknown fields, invalid types,
non-finite/out-of-range values and files over 16 KiB are rejected. Cached styles
are validated when read as well.

Menu rows grow when their text or icons need more height. Shared buttons measure
their text before adding the requested padding. Native control padding and font
styles apply to dropdowns and ordinary egui inputs. Some manually placed controls
and page-specific layouts still have fixed dimensions; extreme combinations need
visual testing at narrow and normal window sizes.

Style companions load off the UI thread at launch and on `spotdesk reload-themes`.
Select the matching palette normally. Explicit reload is also the reliable way to
apply edits to a style companion. Valid selected styles are saved with the existing
palette cache, including light/dark theme pairs. An invalid companion keeps the
last accepted style and reports its error. Removing a companion resets to defaults
on reload while the matching colour palette remains available. If a selected
palette itself disappears, its cached appearance remains available.

### All style options

Numbers are logical points unless noted. Every field is optional. `null` is
accepted only for the optional fields marked “component default” or “pill”.
Radius values are integers from 0 to 255; large values are bounded by the
rendered control's geometry.

| Key | Default | Accepted value / effect |
| --- | --- | --- |
| `button_radius` | Pill | Integer radius; also shapes switch tracks and thumbs, bounded by their size. Explicit corners use `border_width` and `outline` on the track |
| `button_padding` | `[18, 8]` | `[horizontal, vertical]`, each 0–24 |
| `chip_radius` | Pill | Integer radius, including the library sort dropdown trigger |
| `chip_padding` | `[12, 7]` | Padding pair, each 0–24 |
| `input_radius` | Component default | Integer radius |
| `search_radius` | Component default (rounded ends) | Integer radius |
| `control_padding` | `[12, 6]` | Native control padding pair, each 0–24 |
| `menu_radius` | `8` | Integer radius |
| `menu_padding` | `6` | Integer, 0–24 |
| `menu_item_radius` | `6` | Integer radius |
| `menu_item_padding` | `[10, 4]` | Padding pair, each 0–24 |
| `menu_item_height` | `28` | Minimum row height, 24–56 |
| `dialog_radius` | Component default | Integer radius |
| `dialog_padding` | Component default | Integer, 0–40 |
| `border_width` | `1` | Number, 0–4 |
| `focus_width` | `1` | Number, 1–4 |
| `shadow_blur` | Component default | Integer, 0–64 |
| `icon_size` | `16` | Number, 12–24 |
| `font_scale` | `1` | Multiplier, 0.8–1.25 |
| `monospace` | `false` | Boolean; use bundled monospace family |
| `allow_accent_override` | `true` | Boolean; allow the app’s accent preferences to override theme colours |

## macOS Settings themes

Choose **macOS Settings Light** or **macOS Settings Dark** in Appearance. Their
matching style companions install alongside the colour files. For automatic
appearance switching, assign them to the light and dark choices under Follow
system. Existing macOS palettes and user-edited theme files are not replaced.

These presets take their direction from System Settings and Apple's
[semantic colour guidance](https://developer.apple.com/design/human-interface-guidelines/color)
and [button guidance](https://developer.apple.com/design/human-interface-guidelines/buttons):
neutral layered surfaces, restrained blue actions, separate status colours,
compact labels and consistent control geometry. The exact static colours are
SpotDesk approximations, adjusted for readable foreground contrast.

The presets use 6-point action/chip corners, 5-point regular inputs, fully rounded search fields,
10-point menus,
compact menu rows, smaller shared text, subtle outlines and soft popup shadows.
Artwork remains artwork, and the existing layout/navigation remains available.
They use the bundled proportional font and existing icons. They do not install
San Francisco or SF Symbols, provide AppKit controls, add vibrancy/Liquid Glass,
or follow the Mac's chosen accent colour automatically. macOS visual fidelity
still needs verification on an actual Mac.


## User accent selection

Appearance includes **Accent colour** with three choices:

- **Theme** uses the palette's accent and primary-action roles, as before.
- **Custom colour** opens a colour picker and saves the selected RGB colour.
- **Album artwork** derives the accent from the current track's cover using the
  existing artwork-colour cache. If the current cover has no extracted colour,
  the selected theme is used until one is available. An old cover's colour is
  not used as the fallback for a different cover.

### Preserve a theme's own accents

Set `"allow_accent_override": false` in a `.json` palette's matching `.style`
companion, or in the shared/per-mode `style` object of a combined `.theme` file:

```json
{
  "allow_accent_override": false
}
```

This example is a complete `.style` companion. The property is not a colour key
and cannot be placed directly in the palette `.json` file. It defaults to `true`
for existing themes and cached styles. A mode-specific style replaces the shared
style, so repeat the property there if that mode must stay locked too.

When false, the app uses the theme's accent, primary and focus roles and disables
the accent selector with an explanation. Classic, custom and artwork
accent overrides are all suspended. The user's saved choice is preserved and
resumes when an unlocked theme is selected. Artwork background tinting remains
independent. Reload after changing the policy, just as for other style fields.

These are app-wide appearance preferences. User accents override selection,
primary actions and focus without changing the palette files or their caches.
Primary buttons retain the selected RGB; black/white foregrounds and hover states
are chosen for readability. Accent text is adjusted against the theme's surfaces,
and the switch thumb follows its contrasting foreground. Warning, danger,
information and success roles retain the theme's colours. Choosing Theme restores
all original roles.

**Tint backgrounds with album art** is the existing, separate background/visualizer
option. It can be used with any accent source. Changing an accent does not start a
full-page theme reveal or restart playback. Artwork accents reuse the existing
cover extraction pipeline; they do not introduce another Spotify API or artwork
provider. Information notifications retain their existing check-mark icon.

## Reloading and troubleshooting

- **Theme missing from the picker:** check the folder, extension and JSON syntax.
  Keep files below 64 KiB (`.json` and `.theme`), style companions below 16 KiB,
  and the folder below the scanners' limits of 512 entries and 128 themes per
  format. Bundled aliases may be hidden when a combined preset represents them.
- **Edits not appearing:** run `spotdesk reload-themes` or restart. Palette folder
  changes are watched, but explicit reload is the reliable route for style edits
  and combined themes. Ensure you selected the edited filename.
- **Rejected colours or style:** read the theme status/error in Appearance. Use
  only the keys and ranges above. Invalid styles preserve the last accepted
  style; deleting a companion resets its style to defaults on reload.
- **Accent differs from the file:** choose Theme rather than Custom colour or
  Album artwork. Artwork background tinting is a separate preference.
- **Hard-to-read controls:** test text on every surface, hover, selection,
  disabled and keyboard-focus states. Aim for at least 4.5:1 text contrast and
  3:1 for large text and control boundaries. Syntax validation does not certify
  accessibility. Check narrow and normal windows in both appearances.
- **Some elements do not change:** artwork, branded assets, Mini Player skins,
  page layouts and unsupported geometry retain their own behaviour, as described
  above. Themes cannot execute scripts or replace fonts/icons.

To share a theme, distribute its `.theme` file, or its `.json` palette together
with the identically named `.style` companion if used. Recipients copy these
into their own themes folder, reload, and select the theme. Do not include
settings, account data or credentials.
