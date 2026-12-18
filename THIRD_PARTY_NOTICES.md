# Third-party notices

SpotDesk is licensed under **GPL-3.0-only** (see `LICENSE`) and builds on the components below. Its Rust crates are pinned with checksums in `Cargo.lock` and each keeps its own license. This file ships with the application.

## Spotifast

SpotDesk is a fork of **Spotifast** by **Carmine Paolino (crmne) and contributors**. The inherited application, assets and translations come from that project and have been modified for SpotDesk.

- **Upstream project:** https://github.com/crmne/spotifast
- **Upstream baseline:** d0c2f052030b2f53158f7deb5df8fbba37eb68dc
- **Upstream license:** MIT, https://github.com/crmne/spotifast/blob/main/LICENSE
- **Fork changes:** the SpotDesk rename, SpotCore integration, profiles, combined light and dark themes, accent colours and regenerated catalogs.

The inherited code retains the MIT notice below. SpotDesk’s combined application is distributed under GPL-3.0-only; that does not revoke upstream MIT permissions.

<details>
<summary>MIT license text from Spotifast</summary>

```text
MIT License

Copyright (c) 2026 Carmine Paolino

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

</details>

## SpotCore

- **Source:** https://github.com/TharukRenuja/SpotCore
- **License:** GPL-3.0-only, https://github.com/TharukRenuja/SpotCore/blob/main/LICENSE
- **Integration:** SpotCore supplies the Spotify session, the request layer and the playback engine behind the client.
- **Component notices:** SpotCore’s `THIRD-PARTY-NOTICES.md` covers Orpheon (formerly Myspoti), Qt and QtWebEngine, Widevine, the Spotify services, Soloist, Wry and Tao, BoltFFI and NAPI-RS.

**Ship SpotCore’s notices with SpotDesk when those components are included.** The GPL text in this repository’s `LICENSE` covers SpotCore’s own crates; each component listed in its notices keeps its separate license.

## Orpheon (formerly Myspoti)

SpotCore’s GraphQL operation and schema tables and its Spotify API request mappings, which SpotDesk links through SpotCore, are derived from **Orpheon (formerly Myspoti)** by **kota-zo and contributors** and have been modified.

- **Upstream project:** https://github.com/kota-zo/Orpheon
- **Upstream license:** GNU GPL v3, https://github.com/kota-zo/Orpheon/blob/main/LICENSE
- **Integration:** SpotDesk reaches Spotify through SpotCore’s request layer.

**Retain the upstream attribution and applicable notices when redistributing these components.** Distribution of the code or modified versions must comply with GPL v3, including its corresponding-source requirements.

## Shared interface foundation

- **egui and eframe:** by Emil Ernerfeldt and contributors, MIT or Apache-2.0, https://github.com/emilk/egui. SpotDesk uses the `crmne/egui` `apps-0.36.2` fork shared with ZapFast, RekordFlash and TonePush.
- **winit:** by the winit contributors, Apache-2.0 or MIT, https://github.com/rust-windowing/winit, through the `crmne/winit` `apps-0.30` fork.
- **fastframe:** by Carmine Paolino, MIT, https://github.com/crmne/fastframe, at tag `v0.15.4`. It provides text, fonts, icons, themes, the tray, the drawn title bar, updates, atomic file writes, autostart, single-instance control, media controls and device power state.

**The forks keep the upstream egui and winit licenses.** Packaging egui, winit or fastframe requires their notices alongside this file.


<details>
<summary>MIT license for the vendored fastframe updater</summary>

```text
MIT License

Copyright (c) 2026 Carmine Paolino

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

</details>

## Material 3 palettes

- **Crate:** `material-colors` 0.5.0 by Savchenko Ivan “Aiving”, MIT or Apache-2.0, https://crates.io/crates/material-colors.
- **Use:** HCT tonal palettes and Material 3 colour roles seeded from the current artwork, for the accent and album-artwork colour modes.

**The crate’s own license covers the implementation bundled here.** Material Design itself remains Google’s design system.

## Lucide icons

- **Source:** https://lucide.dev
- **License:** ISC, with the Feather-derived icons below under MIT by Cole Bemis.
- **Bundled:** the interface icons under `assets/icons`.

**Keep both notices below when redistributing the icons.**

<details>
<summary>ISC license and Feather MIT notice</summary>

```text
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, corner-up-left, corner-up-right, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

</details>

## Inter font

- **Source:** https://rsms.me/inter/
- **License:** SIL Open Font License 1.1.
- **Bundled:** Inter 4.001 inside `fastframe-fonts`, with its license text in `assets/fonts`.

**The OFL requires this text to travel with the font.**

<details>
<summary>SIL Open Font License 1.1 text</summary>

```text
Copyright (c) 2016 The Inter Project Authors (https://github.com/rsms/inter)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION AND CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

</details>

## Noto Emoji font

- **Source:** https://github.com/googlefonts/noto-emoji
- **License:** SIL Open Font License 1.1.
- **Bundled:** monochrome layout glyphs in `assets/fonts/NotoEmoji.ttf`.

**The OFL requires this text to travel with the font.**

<details>
<summary>SIL Open Font License 1.1 text</summary>

```text
Copyright 2013 Google LLC

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
https://scripts.sil.org/OFL


-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

</details>

## Spotify

SpotDesk uses **Spotify services and the Spotify Web Player**. Spotify, its logo and its player belong to **Spotify AB**.

- **Service provider:** [Spotify](https://www.spotify.com/)
- **Terms:** the services, content and proprietary components remain subject to Spotify’s terms and account permissions.
- **Affiliation:** SpotDesk is not affiliated with, endorsed by or supported by Spotify.
- **Integration:** some service calls use undocumented endpoints that may change without notice.

**SpotDesk’s license does not grant rights to Spotify’s content, trademarks or proprietary software.**

## Spotify Soloist

Optional native playback uses **Spotify Soloist**, downloaded separately from Spotify’s CDN.

- **Vendor:** Spotify
- **License:** proprietary vendor terms. Soloist is not covered by SpotDesk’s GPL license.
- **Integration:** the application launches and controls the separately obtained executable and keeps it updated.
- **Distribution:** Soloist source and binaries are not included in this repository.

**Use and redistribute Soloist only as Spotify’s terms allow.** A separate download does not change the vendor’s terms or account requirements.

## Other dependencies

Most crates in `Cargo.lock` are MIT or Apache-2.0. Two are worth knowing about when you redistribute the binary:

- **symphonia:** **MPL-2.0**. It reads local file metadata. The MPL applies per file to symphonia itself, so its source stays available under the MPL and its notices travel with the build.
- **tiny-skia:** **BSD-3-Clause**. It fills the Winamp playlist’s pixel text.

**Use the dependency sources and metadata for the exact build you distribute.** This overview does not replace the license texts or notices that must accompany individual components.

## Sleeves

The onboarding poster and silent 720p wall video are fetched from [Sleeves](https://github.com/TharukRenuja/Sleeves), copyright (c) 2026 TharukRenuja, published under the [MIT license](https://github.com/TharukRenuja/Sleeves/blob/main/LICENSE). Album artwork belongs to its respective owners. SpotDesk uses an installed FFmpeg executable for decoding; it does not bundle FFmpeg or Sleeves’ renderer.

## Spotify sign-in icon

The Spotify logo SVG in `assets/icons/spotify.svg` comes from [Simple Icons](https://github.com/simple-icons/simple-icons/blob/develop/icons/spotify.svg), whose icon data is distributed under [CC0 1.0](https://github.com/simple-icons/simple-icons/blob/develop/LICENSE.md). The Spotify name and logo remain Spotify’s trademarks.

## Integrated WebM / VP9 wall decoder

`zvidlib-core`, `zvidlib-container`, `zvidlib-vp9-decoder` and their zvidlib support crates are by **Loren Segal**, from https://github.com/lsegal/zvidlib, under the MIT license. SpotDesk uses the WebM parser, the Windows Media Foundation adapter, and the integrated VP9 software decoder; its macOS VideoToolbox adapter calls the OS frameworks directly. Audio codecs and encoders are not enabled. These components are compiled into the application and do not require an external FFmpeg installation.

```text
MIT License

Copyright (c) 2026 Loren Segal

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

```
