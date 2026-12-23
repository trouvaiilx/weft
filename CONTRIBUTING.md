# Contributing to Weft

Weft is a BIT304 final-year project. Bug reports and suggestions are welcome. For anything larger than a small fix, please open an issue first, so nobody writes something that can't be merged.

By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems as [SECURITY.md](SECURITY.md) says, not in a public issue.

## Setting up

[README.md](README.md#running-the-desktop-app) lists what to install and how to run the app. For interface work the browser preview is enough; it needs no Rust.

## Where things go

- `crates/weft-core` has the documents, the merge results and the review digest. It knows nothing about networks or windows.
- `crates/weft-sync` moves changes between computers.
- `apps/desktop` shows what those two produce. It works out no merge, order or difference of its own.
- `docs/` explains why things are the way they are. Start at [docs/00-Home.md](docs/00-Home.md). A change that makes a note wrong corrects the note too.

[DESIGN.md](DESIGN.md) describes the interface and [PRODUCT.md](PRODUCT.md) what Weft is for.

## Before a pull request

1. Run the commands under [Checks](README.md#checks). The same ones run on every pull request.
2. Add a test for what you fixed or added.
3. If the app changed, raise the version once and add to [CHANGELOG.md](CHANGELOG.md), as [Versioning](docs/06-implementation/Versioning.md) says.
4. Keep each commit to one purpose, with a message that starts with `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `ci:` or `chore:` and says why.

## License of what you contribute

Weft is under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). By contributing you agree that your contribution is under the same license, and you confirm that it is yours to give. If you add a font, an icon or other work by someone else, add it and its license to [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
