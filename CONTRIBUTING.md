# Contributing to Weft

Bug reports and suggestions are welcome. For anything larger than a small fix, please open an issue first, so nobody writes something that can't be merged.

By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems as [SECURITY.md](SECURITY.md) says, not in a public issue.

## Setting up

You need Rust (developed on `1.100.1`), Node.js `24` with pnpm, and what [Tauri](https://v2.tauri.app/start/prerequisites/) needs on your system.

```sh
pnpm --dir apps/desktop install --frozen-lockfile
```

Then start the interface and leave it running:

```sh
pnpm --dir apps/desktop dev
```

In a second terminal, build Weft and open its window:

```sh
cargo run -p weft-desktop
```

Changes to the interface show at once. After changes to Rust code, stop the second command and run it again.

**Without Rust:** for interface work, open `http://localhost:1420` in a browser while the first command runs. Weft then shows sample documents and saves nothing. The browser's developer tools work there; in Weft's own window they are off, unless you set `devtools` to `true` in `apps/desktop/src-tauri/tauri.conf.json`.

A Weft that you build uses the same documents as an installed one ([where they are](docs/guides/Installing-Weft.md#your-documents)), and only one of the two can be open at a time. [Packaging](docs/06-implementation/Packaging.md) says how to build the packages.

## Where things go

- `crates/weft-core` has the documents, the merge results and the review digest. It knows nothing about networks or windows.
- `crates/weft-sync` moves changes between computers.
- `crates/weft-eval` measures and checks those two.
- `apps/desktop` shows what `weft-core` and `weft-sync` produce. It works out no merge, order or difference of its own.
- `design/` has the logo, the icons and the pictures in the README. `scripts/` builds, tries and publishes the packages. `samples/` has documents to try.
- `docs/` explains why things are the way they are. Start at [docs/00-Home.md](docs/00-Home.md). A change that makes a note wrong corrects the note too.

[DESIGN.md](DESIGN.md) describes the interface and [PRODUCT.md](PRODUCT.md) what Weft is for.

## Before a pull request

1. Run the commands under [Checks](#checks). GitHub runs the same ones, and a pull request can be merged only when they pass.
2. Add a test for what you fixed or added.
3. If the app changed, raise the version once and add to [CHANGELOG.md](CHANGELOG.md), as [Versioning](docs/06-implementation/Versioning.md) says.
4. Keep each commit to one purpose, with a message that starts with `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `ci:` or `chore:` and says why.

## Checks

```sh
cargo fmt --all -- --check
```

```sh
cargo clippy --workspace --all-targets --locked -- -D warnings
```

```sh
cargo test --workspace --locked
```

```sh
pnpm --dir apps/desktop typecheck
```

```sh
pnpm --dir apps/desktop test
```

```sh
pnpm --dir apps/desktop build
```

GitHub runs them on Windows, macOS and Linux, and also looks for libraries with known faults and for a `THIRD-PARTY-LIBRARIES.txt` that is out of date. A pull request that changes how Weft is packaged builds and tries every package too.

## License of what you contribute

Weft is under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). By contributing you agree that your contribution is under the same license, and you confirm that it is yours to give. If you add a font, an icon or other work by someone else, add it and its license to [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
