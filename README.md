<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="apps/client/static/wordmark.svg" alt="PharmaSpot" width="320"></picture></p>
<p align="center"><b>The pharmacy till that keeps working without internet.</b></p>

<p align="center">
<a href="https://github.com/drkNsubuga/PharmaSpot/actions/workflows/ci.yml"><img src="https://github.com/drkNsubuga/PharmaSpot/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
<a href="https://github.com/drkNsubuga/PharmaSpot/releases/latest"><img src="https://img.shields.io/github/v/release/drkNsubuga/PharmaSpot" alt="Latest release"></a>
<a href="https://github.com/drkNsubuga/PharmaSpot/releases"><img src="https://img.shields.io/github/downloads/drkNsubuga/PharmaSpot/total" alt="Downloads"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License: AGPL-3.0"></a>
</p>

![A sale from start to change, an expired medicine that PharmaSpot refuses to sell, and the owner's page in the evening](docs/images/preview.gif)

> [!WARNING]
> **Version 2.0 is in development. Do not run a shop on it yet.** For daily work, use [the stable 1.x version](https://github.com/drkNsubuga/PharmaSpot/releases/latest).

## Which version is for me?

| | 1.x | 2.0 |
|---|---|---|
| Use it for | Your shop, today | Trying it out |
| Several users and computers | Yes | Not yet |
| Gets | Security fixes | New features |
| Code | [`1.x` branch](https://github.com/drkNsubuga/PharmaSpot/tree/1.x) | This branch |
| Licence | MIT | AGPL-3.0 |

Version 2.0 is written from scratch. It installs beside 1.x and never changes its data. It can [bring over](https://drknsubuga.github.io/PharmaSpot/from-version-1) your 1.x products, stock and sales.

## What 2.0 does

- **Sells fast.** Scan at any time, or search by name, strength or brand. A normal sale takes four actions.
- **Helps with expiry dates.** It tells you which batch to take first, and refuses to sell expired medicine.
- **Handles recalls.** Anybody can stop a dangerous batch in seconds, and sees what is left and which receipts it is on.
- **Sells by box, strip or tablet,** and keeps one correct stock count.
- **Receives deliveries safely.** Staff count, the owner approves.
- **Keeps the owner in control.** Profit, refunds, large discounts and price changes need the owner's PIN.
- **Handles cash, mobile money and card,** alone or two together, refunds, sales on hold, expenses from the drawer, cash-up and daily reports.
- **Survives power cuts.** An open sale comes back, and paying again never charges twice.
- **Moves over from 1.x** with products, stock and all old sales.
- **Reads and writes spreadsheets.** Bring in thousands of products with their stock, and take your data out at any time.
- **Shows the owner the evening at a glance:** was today good, what needs you, is the data safe.
- **Keeps the past at hand:** the sales of any days, old cash-ups and deliveries, and a list of what was changed.
- **Shows VAT if your shop is registered for it,** product by product, on the receipt and in the daily report.
- **Prints your receipt:** logo, address, tax number, 58 or 80 mm rolls or A4.
- **Speaks English, Swahili, French and Arabic.** The last three still need a check by a native speaker. [Can you help?](https://github.com/drkNsubuga/PharmaSpot/issues)
- **Runs without the owner.** Staff count the drawer, and the owner compares each day later.
- **Backs up every day,** also to a USB stick or cloud folder, and checks each copy. A restore can be undone.
- **Tells you about new versions,** and has a page for help. Nothing about your shop is ever sent.

| Stock | On a phone-sized screen | Payment |
|---|---|---|
| ![Stock list with batches and history](docs/images/stock.png) | ![Products on a small screen](docs/images/phone-products.png) | ![Payment on a small screen](docs/images/phone-payment.png) |

**Next:** label printing, then Android and iPhone.

**[Read the manual](https://drknsubuga.github.io/PharmaSpot/)** to see how everything works.

## Try it

Test versions of 2.0 for Windows, macOS and Linux are on the [releases page](https://github.com/drkNsubuga/PharmaSpot/releases), marked **Pre-release**. Try them with sample products, but do not run a shop on them yet. 1.x stays beside it, unchanged.

To run it from the code with sample products, you need [Node.js 24](https://nodejs.org) and [Rust](https://rustup.rs):

```sh
git clone https://github.com/drkNsubuga/PharmaSpot.git
cd PharmaSpot/apps/client
npm install
npm run demo
```

Open <http://127.0.0.1:4173>. The owner PIN is 2468.

For the desktop app, install the [Tauri requirements](https://v2.tauri.app/start/prerequisites/) and use `npm run tauri dev`.

## For developers

Built with [Rust](https://www.rust-lang.org), [SQLite](https://sqlite.org), [Tauri](https://tauri.app) and [Svelte](https://svelte.dev). [AGENTS.md](AGENTS.md) explains the code and its rules, for people and AI assistants. [decisions](decisions) explains why things are the way they are.

`npm run check` runs every test. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before you write code.

## Help and support

- How to use it: [the manual](https://drknsubuga.github.io/PharmaSpot/)
- Questions and ideas: [Discussions](https://github.com/drkNsubuga/PharmaSpot/discussions)
- Something is broken: [Issues](https://github.com/drkNsubuga/PharmaSpot/issues)
- A security problem: [report it privately](SECURITY.md)

## Licence

Copyright © 2026 Patterns Digital Limited and contributors.

Version 2.0 is free software under the [GNU Affero General Public License, version 3](LICENSE). It is provided without any warranty. The app lists the licences of all open-source software inside it. Version 1.x stays under the MIT licence. It was adapted from [Store-POS](https://github.com/tngoman/Store-POS).
