# PharmaSpot 2

Version 1.x lives on the `1.x` branch and gets security fixes only.

A pharmacy till that works without internet. Svelte 5 screens, a Rust core, SQLite, Tauri 2.

## Rules

- **Never copy code, markup, styles or images from PharmaSpot 1.x.** Its upstream has no licence.
- All money, stock and permission rules live in `crates/core`. Screens only show what the core says.
- Money is whole minor units, quantities are whole base units (one tablet). No floating point.
- `Reports` never compares a part of a day with a whole one.
- Never change a released step in `MIGRATIONS` (`crates/core/src/lib.rs`). Add a new one.
- Stock changes only through `stock::record`. Completed sales are never edited; add a refund instead.
- Protected commands start with `self.require_owner()?`. In a screen, wrap them in `asOwner` or `ownerDid`.
- When a screen changes, change its page in `docs` too. Use the exact words of the buttons.
- Buttons are filled, choices are a track (`Chips`), and only boxes you type in have an outline. Money always uses `MoneyField`.
- A picture never replaces the name and strength, and a product without one must look complete.
- Never reward or suggest selling more medicine: no targets, rankings or "also bought".
- Every text a person reads is in `src/lib/texts/en.json`, and in `sw`, `fr` and `ar`. A new text needs all four; `tests/texts.test.ts` checks it. Packs, forms and reasons are stored in English and shown through `src/lib/units.ts`. Use `start`/`end`, never `left`/`right`.
- Wrap names, codes and amounts in `ltr()`, so they stay readable inside Arabic.

## Map

| Path | What |
|---|---|
| `crates/core/src/*.rs` | One file per area: `sale`, `refund`, `delivery`, `stock`, `catalog`, `owner`, `cash`, `report`, `backup`. `v1` reads PharmaSpot 1.x. `sheet` reads and writes spreadsheet files, `import` and `export` decide what is in them |
| `crates/core/src/api.rs` | The list of commands. Add a command here and in `src/lib/core.ts` |
| `crates/core/tests` | `selling`, `shop`, `backup`, `spreadsheet`: rules. `random_days`: money and stock add up whatever happens. `search`, `one_year`: speed and safety on a big shop |
| `crates/devserver` | Serves the web build with the real core, for tests and demos. Never shipped |
| `apps/client/src/routes` | One folder per page |
| `apps/client/src/lib/features` | Logic and parts of a page. `src/lib/ui`: shared components |
| `apps/client/src/lib/bindings` | Generated from Rust by `cargo test`. Never edit |
| `apps/client/tests` | Real screens on the real core. `cashier`, `safety`, `layout`, `phone`, `decisions` |
| `apps/client/src-tauri` | The desktop shell: one window, a command for the core, one to open our own web pages, one to ask for a folder and one to save a spreadsheet, and a thread that makes backups without holding the shop. No rules |
| `scripts/licences.mjs` | Collects the licences of everything we ship, at every `npm run build`. A new part without a licence text stops the build |
| `docs` | The user manual, for shop staff. Plain Markdown and pictures only: no site tool and no code. The maintainers publish it at <https://drknsubuga.github.io/PharmaSpot/> |
| `decisions` | Why things are the way they are |

## Commands (in `apps/client`)

- `npm run check`: everything, prints only failures. Run it before every commit.
- `npm run demo`: the app in a browser with sample products (tests use another port, so both can run; set `WEB_BUILD=build-test` to also keep their files apart), at http://127.0.0.1:4173. The PIN is 2468.
- `npm run tauri dev`: the desktop app.
- `npm run tauri build`: the installer for your system. On Windows, `npm run desktop` then sells something in the real app.

## Releases

Set the version in `Cargo.toml` and `apps/client/package.json`, merge, then push the tag `v<version>`. The Release workflow tests the installers and makes a draft. A person publishes it.
