<h1 align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="design/brand/lockup-dark.svg"><img src="design/brand/lockup.svg" alt="Weft" height="84"></picture></h1>

<p align="center"><b>Write together. See what changed.</b></p>

<p align="center">
  A desktop app for structured documents that several people write.<br>
  It works offline, needs no account, and shows you every change with the name of who made it.
</p>

<p align="center">
  <a href="https://github.com/trouvaiilx/weft/releases/latest"><img src="https://img.shields.io/github/v/release/trouvaiilx/weft?label=release&color=0f766e" alt="Latest release"></a>
  <a href="https://github.com/trouvaiilx/weft/actions/workflows/checks.yml"><img src="https://img.shields.io/github/actions/workflow/status/trouvaiilx/weft/checks.yml?branch=main&label=checks" alt="Checks"></a>
  <a href="LICENSE.md"><img src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-0f766e" alt="License: PolyForm Noncommercial"></a>
</p>

<p align="center">
  <a href="https://github.com/trouvaiilx/weft/releases/latest"><b>Download</b></a> ·
  <a href="docs/guides/Installing-Weft.md">Installing</a> ·
  <a href="docs/guides/Using-Weft.md">Using Weft</a> ·
  <a href="CHANGELOG.md">What's new</a>
</p>

<picture><source media="(prefers-color-scheme: dark)" srcset="design/screenshots/review-dark.png"><img src="design/screenshots/review-light.png" alt="A section open in Weft with its new words marked, beside a list of six changes and who made them"></picture>

## Why Weft

- **Your documents stay with you.** They are files on your computer, and everything works without a connection.
- **You see what changed.** Weft lists what is new since you last looked: what, by whom, and why if they left a note.
- **You settle clashes.** When several people changed the same words, Weft shows each version and you choose.
- **You decide what to share.** One document at a time, on your own network, live over the internet with an invite code, or as a `.weft` file.

## Get Weft

| System | Processors | Packages |
|---|---|---|
| **Windows** 10 and 11 | x64, ARM64, x86 | Installer |
| **macOS** 12.3 and later | Apple silicon, Intel | `.dmg` |
| **Linux** from 2022 on | x64, ARM64, x86, ARMv7, RISC-V | `.deb`, `.rpm`, and `.AppImage` for x64 and ARM64 |

[**Download the latest release**](https://github.com/trouvaiilx/weft/releases/latest). Windows and macOS warn at the first start, because Weft has no paid certificate: [Installing Weft](docs/guides/Installing-Weft.md) shows what to press and how to check your file. After that, Weft offers new versions by itself.

## Good to Know

- LAN Sync is not encrypted, so use it on networks you trust. Live editing is encrypted. [Security](SECURITY.md) has the details.
- Live editing is the newest part, and few people have used it between real computers yet. [Tell us](https://github.com/trouvaiilx/weft/issues) how it goes.

## Behind It

Weft is written in Rust on [Automerge](https://automerge.org), with [Tauri](https://tauri.app) and React for the window. To build it or take part, start with [Contributing](CONTRIBUTING.md). How it works, and why, is in the [design notes](docs/00-Home.md).

## License

Copyright 2026 The Weft Authors. Weft is free for any noncommercial purpose under the [PolyForm Noncommercial License 1.0.0](LICENSE.md); commercial use needs separate permission. What you write in Weft is yours. Fonts and libraries keep [their own licenses](THIRD-PARTY-NOTICES.md).
