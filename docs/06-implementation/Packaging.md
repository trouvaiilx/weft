---
title: Packaging
status: Active
created: 2026-12-25
updated: 2026-12-27
tags:
  - weft
  - packaging
  - releases
related:
  - "[[00-Home]]"
  - "[[Versioning]]"
  - "[[Production-Readiness]]"
  - "[[Known-Limitations]]"
  - "[[Releasing]]"
  - "[[Installing-Weft]]"
---

# Packaging

How Weft becomes something people install, and why it is done this way. Tauri's bundler makes the packages; this note is about what Weft adds or changes.

## 1. Packages

| System | Processors | Packages | Oldest system |
|---|---|---|---|
| Windows | x64, ARM64, x86 (32-bit) | Installer (`-setup.exe`) | Windows 10 |
| macOS | Apple silicon, Intel, and one app for both | `.dmg` | macOS 12.3 |
| Linux | x64, ARM64 | `.deb`, `.rpm`, `.AppImage` | glibc 2.35 (Ubuntu 22.04, Fedora 36) |
| Linux | x86 (i386), ARM 32-bit (ARMv7) | `.deb`, `.rpm` | glibc 2.36 (Debian 12) |
| Linux | RISC-V 64-bit | `.deb`, `.rpm` | glibc 2.41 (Debian 13) |

Not made:

- **AppImage for x86, ARM 32-bit and RISC-V.** The tools that make one are meant to run on the processor it is for, and these builds run on x64.
- **PowerPC, IBM Z, LoongArch, MIPS and ARMv6.** Tauri's updater does not know them, and Tauri has no build tool for them.
- **32-bit macOS, and Windows 7 and 8.** Rust, WebView2 and macOS itself no longer support them.

## 2. Configuration

| File, in `apps/desktop/src-tauri/` | What it holds |
|---|---|
| `tauri.conf.json` | What is the same everywhere: name, identifier, icons, publisher, licence files |
| `tauri.windows.conf.json`, `tauri.macos.conf.json`, `tauri.linux.conf.json` | What only that system has. Tauri adds the right one by itself. A list in it replaces the shared one: the window and the icons of macOS are described there in full |
| `windows/hooks.nsh`, `windows/English.nsh` | What the Windows installer does beyond Tauri's, and its words |
| `Info.plist` | The `.weft` type and why Weft asks for the local network on a Mac |
| `linux/io.weft.desktop.xml` | The `.weft` type on Linux |

The identifier is `io.weft.desktop` on every system. It names the folder with the documents, so it must never change.

## 3. Windows

The installer is for the person who runs it and needs no administrator. It installs to `%LOCALAPPDATA%\Weft`, with an entry in the Start menu and, unless unticked, one on the desktop.

- **`.weft` files.** Tauri's own `fileAssociations` would take them over from any program that had them. `hooks.nsh` offers Weft under **Open with** and **Default apps**, and makes it the default only while nothing else is.
- **Installing over an older version** is chosen at first. Tauri's page has *remove it first* chosen, which is not needed.
- **An older version over a newer one** is not possible without removing Weft first, and the page says why.
- **Removing Weft keeps the documents.** Tauri's box *Delete the application data* means all documents, so it now says so. Ticking it asks once more, with **No** chosen.
- **A running Weft** is closed by Windows itself, which gives it the time to save.

## 4. macOS

The app is signed *ad hoc*: without a certificate, only so that macOS runs it on Apple silicon. macOS therefore blocks the first start until the person allows it. `hardenedRuntime` is off, because it is of use only with a certificate.

**The icon** for macOS 26 and later is `icons/Weft.icon`, with a look for light and one for dark mode. Tauri has Apple's `actool` turn it into `Assets.car`, which needs Xcode 26. With an older Xcode it leaves that out without failing, so `test-macos-app.sh` looks for it. macOS before 26 shows `icon.icns`.

## 5. Linux

The packages add the `.weft` type and its icon to the system. Which program opens it stays the desktop's and the person's choice.

`scripts/build-linux.sh` makes the packages for one processor, inside a container of the oldest system they should run on, because a program does not run on a system older than the one it was built on. x86, ARM 32-bit and RISC-V are built on x64 with a cross-compiler:

```sh
docker run --rm -v "$PWD:/weft" -w /weft ubuntu:22.04 scripts/build-linux.sh x64
docker run --rm -v "$PWD:/weft" -w /weft debian:12 scripts/build-linux.sh armv7
```

## 6. Licences of Other People's Work

`THIRD-PARTY-LIBRARIES.txt` has every library inside Weft with its licence, and every package carries it. After changing a dependency:

```sh
cargo install cargo-about --locked --features cli --version 0.9.3
node scripts/notices.mjs
```

It stops on a licence that `about.toml` does not accept. `--check` only says whether the file is up to date.

## 7. The Format of the Workspace

The folder with the documents has a file `format` with a number (`WORKSPACE_FORMAT`, `crates/weft-core/src/workspace_lock.rs`). A Weft that finds a higher number than its own does not open the folder, changes nothing and asks for a newer version. The number goes up when an older Weft could damage what a newer one wrote.

## 8. Testing a Package

`scripts/smoke.mjs` starts an installed Weft with a `.weft` file and waits until the document is in its workspace. `scripts/test-windows-installer.ps1` installs, opens a file, installs over a running copy, removes, and checks the registry, the shortcuts and the documents after each step. Both stop on a computer where Weft already has documents. `scripts/test-linux-package.sh` does it for a Linux package in a container, and `scripts/test-macos-app.sh` for a `.dmg` on a Mac. GitHub runs all of them ([[Releasing]] §3).

To try an installer next to a real Weft, give it another name:

```sh
pnpm tauri build --config '{"productName":"Weft Test","identifier":"io.weft.desktop.test"}'
```

and pass `-Name 'Weft Test' -Id io.weft.desktop.test` to the script.
