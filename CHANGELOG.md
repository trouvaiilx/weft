# Changelog

What changed in Weft, for the people who use it. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/); [Versioning](docs/06-implementation/Versioning.md) says how they are chosen. How each change was built and checked is in the [Development Log](docs/06-implementation/Development-Log.md).

## [Unreleased]

## [0.6.1] - 2026-12-30

Documents, `.weft` files, LAN Sync and live sessions work with 0.6.0. On Windows and macOS nothing changes.

### Security

- On Linux, another program on the same computer could stop the part of Weft that opens links and keeps a second Weft from starting, with a single message ([RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724)). The library behind it, `zbus`, is updated.

## [0.6.0] - 2026-12-27

Documents, `.weft` files, LAN Sync and live sessions work with 0.5.0.

### Changed

- The app icon is flat and graphite instead of teal. On macOS 26 and later it is white in light mode and graphite in dark mode.

### Fixed

- While several people write in a live document, the last letters you typed no longer disappear for a moment. They were always saved.

## [0.5.0] - 2026-12-27

Documents, `.weft` files, LAN Sync and live sessions work with 0.3.0. For tables, everyone who shares the document needs 0.5.0: an older Weft shows the cells as lines, and editing that section there takes the table away.

### Added

- Tables in a section's text. **Insert table** is the last button above the text; in a table it opens a menu for rows, columns and the header row, and so does a right-click. Tables pasted from other programs stay tables.

## [0.4.0] - 2026-12-25

The first Weft that can be installed. Documents, `.weft` files, LAN Sync and live sessions work with 0.3.0.

### Added

- Weft has a logo and an icon.
- Weft can be installed, on Windows, macOS and Linux and on every processor it can be built for. Removing it keeps your documents unless you say otherwise.
- Weft looks for a newer version once a day and installs it when you say so. It takes only files that its authors signed. **Settings → About** turns the daily look off.
- Open a `.weft` file from your file manager and it opens in Weft. If you already have that document, your copy opens and stays as it is.

### Fixed

- Fast typing no longer doubles or loses letters, and no longer takes out what someone else wrote at the same moment. It happened between saving and drawing, so mostly on slow computers and in large documents.
- Importing a document that you already have opens your copy. It used to end in an error with a long number.
- When its window cannot be opened, Weft says so. It used to just not appear.
- Error messages at the top of the window can be read in the dark theme.
- An older Weft does not open documents that a newer one has changed in a way it could damage.

## [0.3.1] - 2026-12-25

Documents, `.weft` files, LAN Sync and live sessions work with 0.3.0.

### Fixed

- Starting Weft a second time shows the window that is already open. Two copies used to write over each other's documents.
- When changes cannot be saved, for example because the disk is full, Weft says so, keeps trying, and asks before closing. It used to show them as saved.
- What you type in one document is saved even if the next thing you do there does not work.
- One damaged document no longer keeps all the others from opening. Weft says that it can't be read and leaves its files alone.
- A damaged `.weft` file, or a garbled message from another computer, is refused. Some could close Weft.
- When Weft cannot start, it says why. When its window cannot be drawn, it offers to reload.
- Invite codes keep working after a start at which Weft could not read its live settings.
- With many or large documents, Weft no longer pauses after every change.

### Security

- LAN Sync opens a network port only once you share a document or turn on discovery, not when Weft starts. Its address appears then.
- Web pages in a browser can no longer talk to LAN Sync, and one computer can no longer hold any number of connections to it.
- Weft's window runs only its own code, whatever a document contains.

## [0.3.0] - 2026-12-23

Documents, `.weft` files, LAN Sync and live sessions work with 0.2.0. Copies of Weft before 0.3.0 do not ask about clashing words.

### Added

- The review shows where several people changed the same words at once, with each person's version and who wrote it. Keep one, or both where that makes sense. Until now `10` changed to `15` by one person and `20` by another could become `25` without a word.
- It also asks when a "not" came or went in a sentence that someone else changed too.

### Fixed

- When two people replace the same word while live, both words stay whole instead of being mixed letter by letter.

## [0.2.0] - 2026-12-23

Documents, `.weft` files, LAN Sync and live sessions work with 0.1.0.

### Added

- A home page to start from: name a document, choose a set of sections, import a `.weft` file, join a live document, or open a recent one.
- Split view: up to four panes, each with its own document, section and review digest.
- **Go to section** in the review digest marks what changed in the text, and the digest names each formatting change.
- Full screen (`F11`), the next find match (`Ctrl+G`), a searchable page of keyboard shortcuts (`Ctrl+/`), and shortcuts for a new document, importing, moving between sections and adding one.
- The app's version and licenses in **Settings → About**.
- A license for Weft itself: [PolyForm Noncommercial 1.0.0](LICENSE.md).

### Changed

- A redesigned interface with a collapsible sidebar and no title bar. Settings open on Profile and say less.
- Buttons that delete fill up first, and work only once they are full.
- Opening a change in the review digest no longer moves the editor.
- Cut-off text fades out instead of ending in dots.
- The panes of the last session are offered on the home page instead of opening by themselves.

### Removed

- The browser's own shortcuts and developer tools in the app window.

## [0.1.0] - 2026-12-22

The first version, never tagged.

### Added

- Structured documents of nested sections, saved on this computer and usable offline.
- Review: what changed since you last looked, who changed it, and why if they said so.
- Section text with headings, lists, quotes, bold, italic, strikethrough, code and links.
- LAN Sync on a local network, and `.weft` files to hand a document over.
- Live editing with an invite code, on a local network or over the internet.
- Themes, fonts and accessibility settings.
