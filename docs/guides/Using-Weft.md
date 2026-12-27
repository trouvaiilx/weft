---
title: Using Weft
status: Active
created: 2026-12-26
updated: 2026-12-27
tags:
  - weft
  - guide
related:
  - "[[00-Home]]"
  - "[[Installing-Weft]]"
  - "[[Known-Limitations]]"
---

# Using Weft

To install it, see [Installing Weft](Installing-Weft.md).

## Try It with a Sample

[`campus-hackathon-plan.weft`](../../samples/campus-hackathon-plan.weft) is a made-up plan. Avery drafted it; Noor and Daniel each changed a copy offline, both of them **3.1 Catering**, and then synced.

1. Start Weft and give the name that others will see.
2. On the home page, choose **Import .weft** (`Ctrl+O`) and pick the file.
3. The review digest on the right lists 6 changes since Avery's draft. Open one to read it, with the note its author left. **Go to section** shows it marked in the text.
4. **Mark reviewed** clears the list. From then on it shows only what is new.

Everyone who imports the file has the same document, so you can go on and share it with each other as below. To start over, delete it from the sidebar and import it again.

## Share on Your Own Network

1. One person opens **LAN Sync** in the sidebar and ticks the document under **Share from this device**. It is shared until that person closes Weft.
2. The others open **LAN Sync** and enter that person's IP address, and the port that their **LAN Sync** window shows, under **Connect to a peer**.
3. They choose **Fetch catalog**, then **Sync**.

On Windows, `ipconfig` shows the IP address. If Windows asks whether Weft may use the network, allow it on private networks. LAN Sync is not encrypted, so use it on networks you trust.

## Write Together Live

Live editing works on the same network and over the internet. It is off until you turn it on, one document at a time.

1. Open a document and choose **Go live** at the top. Copy the invite code and send it to the people you want to work with. Anyone who has the code can join and edit, until you choose **New invite…**.
2. They choose **Join a live document** in the sidebar and paste the code. Keep Weft open while they join: the code points to your computer. They get a copy of the document.
3. Everyone's changes appear as they type. You see their cursors, and in the outline where they are. The people at the top open a list with each connection, and **Follow** goes where that person goes.
4. **Stop live** takes only you out, and the document stays on your computer. **Go live** again brings you back with the same code.

If two computers cannot reach each other directly, the connection goes through a public relay run by n0, the makers of [iroh](https://www.iroh.computer). It passes on encrypted data and cannot read your documents, but it sees your IP address. If that matters, do not take the document live.

## Format Text

The buttons above a section's text make headings, lists, quotes, links and tables. Typing `# `, `- ` or `1. ` at the start of a line works too.

**Insert table** adds a table below the line you are in. `Tab` goes to the next cell, and from the last one to a new row. While you are in a table the same button opens a menu for rows, columns and the header row, and so does a right-click. Everyone you share the document with needs Weft 0.5.0 or newer: an older one shows the cells as lines, and editing the section there takes the table away.

## Work in Several Panes

Drag a document or a section from the sidebar to an edge of the editor to open it beside what you are reading, or to the middle to open it there. **Open in Split View** in its menu does the same. There can be four panes, and two of them can show the same document.

Drag the line between panes to resize them; double-click it to make them equal. Drag a pane by the dots at its left end to move it.

## Keyboard Shortcuts

`Ctrl+/` lists every shortcut and finds them by name or by the keys you press.

| Keys | What they do |
|---|---|
| `Ctrl+N` | Home page, ready for a new document |
| `Ctrl+O` | Import a `.weft` file |
| `Ctrl+F`, then `Ctrl+G` | Find in the document, then the next match |
| `Alt+↑`, `Alt+↓` | Previous and next section |
| `Ctrl+Shift+Enter` | New section below |
| `Ctrl+Shift+D` | Show or hide the review digest |
| `Ctrl+\`, `Ctrl+Shift+\` | Split to the right, split down |
| `Ctrl+1` to `Ctrl+4` | Go to a pane |
| `Ctrl+Shift+W`, `Ctrl+Shift+T` | Close a pane, bring it back |
| `F11` | Full screen |

On macOS use `⌘` for `Ctrl`, `⌥⌘` for `Alt` with the arrows, and `⌃⌘F` for full screen.
