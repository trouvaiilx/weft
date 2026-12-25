# Security

## Supported versions

Only the latest release gets fixes. Weft looks for a newer version once a day and offers it.

## Reporting a problem

Please don't describe a security problem in a public issue.

- Use **Report a vulnerability** on the repository's [Security tab](https://github.com/trouvaiilx/weft/security).
- If that button is not there, [open an issue](https://github.com/trouvaiilx/weft/issues/new) that says only that you have a security report. A maintainer will reply with a private way to send it.

Say which version you have (**Settings → About**), what an attacker can do, and how to see it happen. This is a student project without a guaranteed response time, but reports are read.

## What to expect from Weft

Some limits are known and written down in [Known Limitations](docs/06-implementation/Known-Limitations.md):

- **LAN Sync is neither encrypted nor authenticated.** Anyone on the same network can read what is being synced, and can fetch and change a document while it is shared. Use it on networks you trust. Weft opens no port for it until you share something or turn on discovery, and refuses web pages.
- **An invite code is the key to a live document.** Anyone who has it can join and edit until you choose **New invite…**. Live connections are encrypted, also when they pass through a relay; the relay sees IP addresses.
- **Names are not proof of identity.** People choose their own display name.
- **Packages are not signed with a certificate,** so Windows and macOS cannot say who made them. [Installing Weft](docs/guides/Installing-Weft.md#check-a-file) says how to check one. Updates that Weft installs by itself are signed with Weft's own key and refused otherwise.
- **Documents are not encrypted on disk.** They are as safe as your computer account.

A way around one of these limits that makes it worse than described is worth reporting.
