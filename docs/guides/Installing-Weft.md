---
title: Installing Weft
status: Active
created: 2026-12-25
updated: 2026-12-25
tags:
  - weft
  - guide
  - installation
related:
  - "[[00-Home]]"
  - "[[Packaging]]"
  - "[[Releasing]]"
  - "[[Known-Limitations]]"
---

# Installing Weft

Get Weft from its [release page](https://github.com/trouvaiilx/weft/releases/latest) and from nowhere else. The table there says which file is for your computer.

Weft has no paid certificate, so Windows and macOS do not know who made it and warn you at the first start. That is expected. [Check the file](#check-a-file) first if you want to be sure that it is the real one.

## Windows

You need Windows 10 or 11.

1. Open `Weft_…-setup.exe`. If *Windows protected your PC* appears, choose **More info**, then **Run anyway**.
2. Follow the setup. It installs Weft for you alone and needs no administrator.

If **Smart App Control** is on, which it is on some new Windows 11 computers, Windows does not let you run Weft at all. Turning it off makes Windows less strict about every program, and on some versions it cannot be turned on again, so think twice before you do that for Weft.

**To remove it:** Windows **Settings → Apps → Installed apps → Weft → Uninstall**. Your documents stay, unless you tick **Also delete all my Weft documents on this computer** and confirm it.

## macOS

You need macOS 12.3 or later.

1. Open the `.dmg` file and drag Weft onto **Applications**.
2. Open Weft. macOS says that it cannot check it. Close that message.
3. Open **System Settings → Privacy & Security**, scroll down to the line about Weft and choose **Open Anyway**. On macOS 14 and earlier you can also right-click Weft in **Applications** and choose **Open**.

You do this once. Updates that Weft installs do not ask again.

macOS 15 and later also asks whether Weft may find devices on your local network. LAN Sync and live editing on the same network need that.

**To remove it:** drag Weft from **Applications** to the Bin. Your documents stay.

## Linux

You need a system from 2022 or later with WebKitGTK 4.1, which the packages install when it is missing.

**Debian, Ubuntu, Mint:**

```sh
sudo apt install ./Weft_*_amd64.deb
```

**Fedora:**

```sh
sudo dnf install ./Weft-*.x86_64.rpm
```

**Any other:** make the `.AppImage` a program and start it.

```sh
chmod +x Weft_*.AppImage
./Weft_*.AppImage
```

An AppImage adds nothing to your system, so there is no menu entry and `.weft` files have no icon.

**To remove it:** `sudo apt remove weft` or `sudo dnf remove weft`, or delete the `.AppImage`. Your documents stay.

## Opening `.weft` Files

Double-click one, and it opens in Weft. If you have that document already, your own copy opens, and nothing from the file is added to it. If another program opens your `.weft` files, it keeps them: right-click a file and choose Weft under **Open with** to change that.

## Updates

Once a day, Weft asks GitHub whether there is a newer version. GitHub sees your IP address then, as with any page you open there, and nothing about you or your documents is sent. **Settings → About → Look for updates daily** turns it off.

When there is one, **Update to …** appears at the bottom left. Nothing is downloaded until you press it and confirm. Weft then checks that the file is really from its authors, saves your documents, and starts again as the new version. If anything goes wrong on the way, the Weft you have stays.

Weft from a `.deb` or `.rpm` belongs to your system's package manager, so there Weft shows you the download page instead.

## Your Documents

They are on your computer, in this folder:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\io.weft.desktop\workspace` |
| macOS | `~/Library/Application Support/io.weft.desktop/workspace` |
| Linux | `~/.local/share/io.weft.desktop/workspace` |

Neither an update nor removing Weft touches it. To make a backup, close Weft and copy the folder. **Export to .weft** saves a single document.

## Check a File

Every release has a list of checksums, `SHA256SUMS`. This prints the checksum of a file, which must be the same as in the list:

```powershell
Get-FileHash .\Weft_0.4.0_x64-setup.exe
```

On Linux, with the list next to the file:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

GitHub also keeps a proof that a file was built from Weft's code by Weft's own workflow. With the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify Weft_0.4.0_x64-setup.exe --repo trouvaiilx/weft
```

## Something Went Wrong?

[Open an issue](https://github.com/trouvaiilx/weft/issues) and say which file you used, which system you have and what you saw.
