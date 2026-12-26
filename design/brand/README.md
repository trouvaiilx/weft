# Weft's Mark

The mark is a w written with one thread. It crosses over itself, and its second half is teal. The user chose it on 2026-12-25 from three directions.

| File | Use |
|---|---|
| `symbol.svg`, `symbol-dark.svg` | The mark on light and on dark |
| `lockup.svg`, `lockup-dark.svg` | The mark with the name |
| `app.svg` | The app icon at 48 px and above; `app-small.svg` for 20 to 40 px, `app-16.svg` for 16 px |
| `app-macos.svg` | The app icon with the margin macOS icons have |
| `document.svg` | A `.weft` file at 48 px and above; `document-small.svg` and `document-16.svg` below |
| `installer-side.svg`, `installer-header.svg` | The pictures in the Windows installer |
| `social-preview.png` | What a link to the repository shows (GitHub: **Settings → General → Social preview**) |

`python design/brand/build_icons.py` draws every file in `apps/desktop/src-tauri/icons` from these. `apps/desktop/src/components/WeftMark.tsx` and `apps/desktop/public/favicon.svg` are copies of `symbol.svg` and `app.svg`; change them together.

| Colour | On light | On dark | On the teal tile |
|---|---|---|---|
| First half | `#171717` | `#f7f7f7` | `#ffffff` |
| Second half | `#0f766e` | `#2dd4bf` | `#5eead4` |

In one colour, both halves take it. Leave at least the width of one stroke free around the mark, and do not use it below 16 px. All shapes are outlines, so no font is needed. Nobody has searched trademark registers for this mark yet.
