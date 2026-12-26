# Third-Party Notices

Weft's own code and documents are under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). What follows is the work of others. It stays under its own terms, which Weft's license does not change or restrict.

The code libraries inside the app are in [THIRD-PARTY-LIBRARIES.txt](THIRD-PARTY-LIBRARIES.txt), each with its license.

## Bundled fonts

These font files are in `apps/desktop/public/fonts/` and ship inside the app. All of them are under the SIL Open Font License, Version 1.1, printed below. Each folder also has its `OFL.txt`, and the app shows them in **Settings → About**.

| Font | Copyright | Source of the files | Files |
|---|---|---|---|
| Inter | Copyright 2016 The Inter Project Authors (<https://github.com/rsms/inter>) | [`@fontsource-variable/inter`](https://www.npmjs.com/package/@fontsource-variable/inter) `5.3.2` | `inter/inter-latin-wght-normal.woff2` |
| Literata | Copyright 2017 The Literata Project Authors (<https://github.com/googlefonts/literata>) | [`@fontsource-variable/literata`](https://www.npmjs.com/package/@fontsource-variable/literata) `5.3.1` | `literata/literata-latin-wght-normal.woff2` |
| Atkinson Hyperlegible Next | Copyright 2020-2024 The Atkinson Hyperlegible Next Project Authors (<https://github.com/googlefonts/atkinson-hyperlegible-next>) | [`@fontsource-variable/atkinson-hyperlegible-next`](https://www.npmjs.com/package/@fontsource-variable/atkinson-hyperlegible-next) `5.3.1` | `atkinson-hyperlegible-next/atkinson-hyperlegible-next-latin-wght-normal.woff2` |
| OpenDyslexic | Copyright (c) 2019-07-29, Abbie Gonzalez (<https://abbiecod.es>), with Reserved Font Name OpenDyslexic. Copyright (c) 12/2012 - 2019 | [`@fontsource/opendyslexic`](https://www.npmjs.com/package/@fontsource/opendyslexic) `5.3.1` | `opendyslexic/opendyslexic-latin-400-normal.woff2`, `opendyslexic/opendyslexic-latin-700-normal.woff2` |

The files are the Latin subsets as Fontsource publishes them, byte for byte; Weft has not changed them. The Open Font License lets anyone use, share and change the fonts, commercially too, but not sell them on their own.

### SIL Open Font License, Version 1.1

```text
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

## Libraries

Weft is built with open-source libraries that are downloaded when it is built, not kept in this repository. The ones it uses directly:

| Library | License |
|---|---|
| [Automerge](https://github.com/automerge/automerge) | MIT |
| [iroh](https://github.com/n0-computer/iroh) | MIT or Apache-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) and its dialog and opener plugins | MIT or Apache-2.0 |
| [Tokio](https://github.com/tokio-rs/tokio), [tokio-tungstenite](https://github.com/snapview/tokio-tungstenite) | MIT |
| [mdns-sd](https://github.com/keepsimple1/mdns-sd), [Serde](https://github.com/serde-rs/serde), [serde_json](https://github.com/serde-rs/json), [thiserror](https://github.com/dtolnay/thiserror), [uuid](https://github.com/uuid-rs/uuid), [base64](https://github.com/marshallpierce/rust-base64), [futures-util](https://github.com/rust-lang/futures-rs), [unicode-segmentation](https://github.com/unicode-rs/unicode-segmentation) | MIT or Apache-2.0 |
| [BLAKE3](https://github.com/BLAKE3-team/BLAKE3) | CC0-1.0 or Apache-2.0 |
| [React](https://github.com/facebook/react), [Tiptap](https://github.com/ueberdosis/tiptap), [ProseMirror](https://github.com/ProseMirror) | MIT |
| [Lucide](https://github.com/lucide-icons/lucide) (icons) | ISC |

`Cargo.lock` and `apps/desktop/pnpm-lock.yaml` list every library with its exact version. All of them are under permissive licenses, except five small ones that Tauri brings in under the Mozilla Public License 2.0 (`cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`, `selectors`), used unchanged.
