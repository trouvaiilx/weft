---
title: Releasing
status: Active
created: 2026-12-25
updated: 2026-12-26
tags:
  - weft
  - releases
  - updates
related:
  - "[[00-Home]]"
  - "[[Versioning]]"
  - "[[Packaging]]"
  - "[[Installing-Weft]]"
---

# Releasing

A tag makes GitHub build Weft for every system in [[Packaging]] §1, install and start what it built, sign it, and leave a **draft** release. Nobody gets anything until a person publishes the draft.

## 1. Once: the Key for Updates

Weft installs an update only if it is signed with the key whose public half is in `tauri.conf.json` (`plugins.updater.pubkey`). Until there is one, Weft does not look for updates and `release.yml` refuses to make a release. Weft's key was made on `2026-12-26`, so this is done.

The owner of the repository runs this once, signed in to the [GitHub CLI](https://cli.github.com):

```sh
node scripts/new-update-key.mjs
```

It makes the key in the folder `.weft-release` of your home folder, gives it to the `release` environment of the repository, and writes the public half into `tauri.conf.json`, which is then committed.

- **Keep a copy of that folder** in a safe place that is not the same computer. When the key is lost, no installed Weft can update itself again, and everyone has to install the next version by hand.
- **Show it to nobody.** Whoever has it, and can publish on the release page, can put a program on every computer with Weft.

Only tags `v*` can use the `release` environment, and with it the key (**Settings → Environments → release**). You can also require your approval there before the key is used.

## 2. Making a Release

Every version that changes the app and is stable gets a release. Stable means that every check on `main` and every package test passed, and that no known fault can lose or damage someone's work.

1. Give Weft its version ([[Versioning]] §4) and merge it.
2. Tag that commit on `main` and push the tag:

   ```sh
   git tag v0.4.0
   git push origin v0.4.0
   ```

3. Wait for **Release** under **Actions**. It stops at once if the tag, the root `Cargo.toml` and `CHANGELOG.md` do not agree.
4. Open the draft on the release page. Install one of the files, and read the text: it is this version's part of `CHANGELOG.md`, then `.github/release-notes.md`.
5. Publish it. Its files and its tag are locked from then on; the text can still be changed. From then on `releases/latest/download/latest.json` is this version's, and every Weft finds it within a day.

A release that turns out bad is not taken back: installed copies do not go to a lower version. Make a new one with a higher number. Until it is there, setting the version before it as the *latest* release keeps others from getting the bad one.

## 3. What the Workflow Does

| Job | What it does | Rights |
|---|---|---|
| `check` | Compares the tag, the version, the changelog and the key | Read |
| `windows`, `macos`, `linux` | Build the packages. Linux builds run in containers of the oldest supported system | Read, no secrets |
| `windows`, `macos-test`, `linux-test` | Install each package, open a `.weft` file with it, remove it, and check that the documents stay | Read, no secrets |
| `draft` | Signs, writes `latest.json` and `SHA256SUMS`, has GitHub record where the files were built, and makes the draft | Write, and the key |

The jobs that run other people's code, which building does, never see the key. The one that has it builds nothing: it runs `scripts/release.mjs` and Tauri's signing tool.

A pull request that changes packaging runs all of it except `draft`, so a mistake shows before there is a tag.

## 4. How Weft Updates Itself

`apps/desktop/src-tauri/src/updates.rs`, with `tauri-plugin-updater`:

1. Once a day, or when asked, it reads `latest.json` from the latest release.
2. If that has a higher version for this system, processor and kind of package, the sidebar says so.
3. When the person agrees, it downloads the file and checks the signature. The signature also holds the version, so that an old file cannot be passed off as a new one.
4. It saves every document, closes them, and installs: on Windows by running the installer, on macOS and with an AppImage by putting the new app in the place of the old one.
5. Weft starts again.

If the download breaks off, or the file is damaged or not from Weft's authors, nothing is installed and Weft goes on running. The window cannot reach the updater: it can only ask for these steps.

## 5. What GitHub Enforces

Set on `2026-12-26`, under **Settings** of the repository. Nobody is exempt, the owner included; the owner can change the rules there.

| Rule | What it does |
|---|---|
| Ruleset **Main** | `main` changes only through a pull request whose eight checks passed (`checks.yml`). It cannot be deleted or rewritten |
| Ruleset **Version tags** | A tag `v*` cannot be moved or deleted |
| Immutable releases | The files of a published release cannot be exchanged, and its tag name cannot be used again |
| Environment `release` | Only a tag `v*` gets the key |
| Merging | By merge commit, so that each commit stays; the branch is deleted afterwards |
| Private vulnerability reports, Dependabot alerts | On. Dependabot opens no pull requests by itself |

When a job in `checks.yml` gets another name, the ruleset **Main** needs the new name too, or no pull request can be merged.

## 6. A Certificate, One Day

Windows and macOS stop warning about Weft only when it is signed with a certificate that costs money each year. The place for it is the `windows` and `macos` jobs (`bundle.windows.signCommand`, `bundle.macOS.signingIdentity` and notarization in Tauri's configuration). The key of §1 stays as it is.
