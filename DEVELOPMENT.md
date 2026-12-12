# Ristréo — developer documentation

> Just want to use Ristréo? Read the [README](README.en.md) instead. Français : [DEVELOPPEMENT.md](DEVELOPPEMENT.md). The French file is the reference: it holds the detailed feature status table and is updated first.

Ristréo is a desktop application (Windows, macOS, Linux) for writing quotes (*devis*) and invoices (*factures*) that comply with French law. It is local-first: offline, no account, data stays on the user's machine. The user interface, the business documentation (`docs/rules/`) and the code comments are in French.

## Priorities

In this order, when they conflict:

1. **Compliance** with [`docs/rules/DEVIS.md`](docs/rules/DEVIS.md) and [`docs/rules/FACTURE.md`](docs/rules/FACTURE.md) (rule identifiers `D-xx` / `F-xx`).
2. **Speed**: a typical quote for an existing client in under a minute.
3. **Usable without training.**
4. **Modern, customisable design.**

## Status

Milestones J0 to J7 are delivered (version **0.3.0** published, **0.4.0** prepared locally, December 2026):

| Milestone | Content |
|---|---|
| J0 | Factur-X prototype with Typst (PDF/A-3 + CII XML), validated by veraPDF and Mustang |
| J1 | Company wizard, clients, catalogue (*Carte*), reusable templates (*Mélanges*), keyboard entry, command palette, gap-free numbering, immutable validation, chained audit log, blocking checks |
| J2 | Factur-X in production, deposit / progress / final invoices, credit notes, amendments, VAT exemption thresholds, backup and export |
| J3 | 8 document themes, templates with variables, optional quote lines, CSV import/export, e-mail sending, reminders, UI customisation |
| J4 | Abstract interface to an approved e-invoicing platform (*plateforme agréée*, PA) with a **simulated** platform only, lifecycle statuses, payments, e-reporting, received invoices |
| J5 | In-app updates from GitHub Releases (signed), database copy before migrations, GitHub Actions release pipeline |
| J6 | "Sent" status only after an actual send (or "Mark as sent"), reliable legal form pre-fill from the INSEE nomenclature, honest sending without SMTP, dialog focus and Escape, user-facing release notes (`NOUVEAUTES.md`); published as 0.3.0 |
| J7 | Rules to renew on one line, filtered by the company profile; slimmer sidebar ("More…" group, Reminders and E-reporting shown only when relevant); settings reordered, plain-language backups; version 0.4.0 prepared locally, not published |

Open items:
- the first-half-2027 legal rates (not published yet on 11/12/2026);
- connecting to a real PA;
- the UX improvements listed in [`docs/ameliorations.md`](docs/ameliorations.md) (in French).

Planned milestones, written from the 0.2.0 review (in French):

| Milestone | Content |
|---|---|
| [J8](docs/jalons/J8.md) — Simpler entry | Editor (columns, collapsible preview, primary action and menu, inline errors), catalogue as list + side panel, lighter templates and forms, free-form dates |
| [J9](docs/jalons/J9.md) — First steps | Sample data in a separate database, onboarding checklist, e-mail provider presets, per-screen help |

The milestone reports are in [`docs/jalons/`](docs/jalons/) (in French).

## Technical stack

| Layer | Choice |
|---|---|
| Language | Rust, edition 2024 (≥ 1.97) |
| Desktop shell | [Tauri 2](https://v2.tauri.app/) (`tauri` 2.13), `tauri-plugin-updater` 2.14 |
| UI | [Leptos](https://leptos.dev/) 0.8 (client-side rendering, WebAssembly), served by [Trunk](https://trunkrs.dev/) |
| Storage | SQLite via `rusqlite` (bundled) |
| PDF | [Typst](https://typst.app/) embedded (`typst`, `typst-pdf` 0.15), PDF/A-3b |
| Factur-X | `quick-xml` (CII XML), `lopdf` (XMP metadata, [ADR 0001](docs/decisions/0001-facturx-avec-typst.md)) |
| Money | `rust_decimal` everywhere, never floats |
| Errors | `thiserror` in libraries |

## Architecture

```
ristreo-domaine    pure rules: model, calculations, legal notices, blocking checks, dated rules. No I/O.
ristreo-stockage   SQLite: migrations, repositories, transactional numbering, chained audit log, backups
ristreo-documents  CII XML, Typst → PDF/A-3, Factur-X assembly, themes
ristreo-ui         Leptos UI (wasm32-unknown-unknown); talks to the app only through Tauri commands
src-tauri          Tauri app: commands, wiring, files, network (company lookup API, SMTP, PA, updater)
```

Allowed dependencies: `stockage → domaine`, `documents → domaine`, `ui → domaine` (types only), `src-tauri → domaine, stockage, documents`. No cycles. The domain crate never touches the file system, the network, the system clock or SQLite.

Key invariants (see [`CLAUDE.md`](CLAUDE.md) for the full list):
- **Numbering**: a number is assigned only on validation, inside a SQLite transaction. Each series (invoices, credit notes, quotes) is continuous, with no gap and no duplicate.
- **Immutability**: a validated invoice is never modified or deleted; a correction is a credit note.
- **Dated rules**: every legal notice, rate or threshold lives in a `regle(valide_du, valide_au, valeur)` table and is resolved by the document's issue date. New values ship as append-only TSV batches (`crates/ristreo-domaine/regles/NNNN-*.tsv`), inserted by the migration with the same number.
- **Audit log**: append-only, hash-chained.

Architecture decisions are recorded in [`docs/decisions/`](docs/decisions/) (ADRs, in French).

## Prerequisites

Verified on Linux (Ubuntu 24.04). macOS and Windows are built by CI but not tested by hand.

- Rust stable ≥ 1.97 via [rustup](https://rustup.rs/), then `rustup target add wasm32-unknown-unknown`
- `cargo install trunk --locked` and `cargo install tauri-cli --version "^2" --locked`
- Linux system libraries: `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev`
- macOS: Xcode or `xcode-select --install`. Windows: Microsoft C++ Build Tools and WebView2.
- To validate Factur-X files: Java 17+, then veraPDF and Mustang in `outils/` (see the header of `scripts/valider-facturx.sh`).

## Commands

```sh
cargo tauri dev                                         # run the app (Trunk on port 1430)
cargo test --workspace                                  # tests
cargo fmt --all -- --check                              # formatting
cargo clippy --workspace --all-targets -- -D warnings   # lints (unwrap/expect denied outside tests)
cargo build -p ristreo-ui --target wasm32-unknown-unknown   # build the UI only
cargo tauri build --bundles deb                         # .deb package (no signing key needed)
cargo run -p ristreo-documents --example demo           # demo invoices, credit note and quote in target/demo/
cargo run -p ristreo-stockage --example base_demo -- <base.sqlite3>   # demo database (company, client, catalogue, template)
scripts/valider-facturx.sh                              # PDF/A-3 (veraPDF) and Factur-X (Mustang) validation
scripts/version.sh X.Y.Z                                # bump the version (workspace Cargo.toml is the single source)
scripts/notes-de-version.sh [--exiger] [vX.Y.Z]         # release notes: NOUVEAUTES.md section (--exiger: fail without it)
```

## Releasing

Pushing a `vX.Y.Z` tag runs `.github/workflows/publier.yml`, which:
1. checks that the tag matches the workspace version and that the signing key is present;
2. runs the full test suite;
3. builds and signs Linux (AppImage, `.deb`), Windows (NSIS) and macOS (universal);
4. creates a **draft** GitHub Release with `latest.json`.

Installed copies are only offered the update once the draft is published by hand.

The full procedure, the twice-yearly legal rates routine (1 January and 1 July) and what to do if the signing key is lost are in [`docs/publier-une-version.md`](docs/publier-une-version.md) (in French).

## Contributing

- Commits follow Conventional Commits, written in French: `type(scope): summary`. Scopes are the crate names without prefix (`domaine`, `stockage`, `documents`, `ui`, `app`), plus `jalons`, `regles`, `agents`.
- Business identifiers are in French without accents (`Facture`, `valider_facture`), technical ones in English (`Error`, `config`).
- Every legal rule has at least one test whose name cites its identifier, e.g. `f53_indemnite_40_absente_pour_particulier`.
- Never edit a committed migration or rules batch: add a new one.

## Legal notice

Ristréo is **not** legal, tax or accounting advice. The rules in `docs/rules/` were compiled from web research, without a lawyer or chartered accountant, and are not guaranteed to be complete. Items marked `[C]` have not been double-checked. Have the rules reviewed by a professional before any production use. The user remains responsible for the VAT rate chosen and the accuracy of the documents issued.

## Licence

To be decided.
