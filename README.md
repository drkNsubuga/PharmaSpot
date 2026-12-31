<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="apps/client/static/wordmark.svg" alt="PharmaSpot" width="320"></picture></p>
<p align="center"><b>The pharmacy till that keeps working without internet.</b></p>

<p align="center">
<a href="https://github.com/drkNsubuga/PharmaSpot/actions/workflows/ci.yml"><img src="https://github.com/drkNsubuga/PharmaSpot/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
<a href="https://github.com/drkNsubuga/PharmaSpot/actions/workflows/security.yml"><img src="https://github.com/drkNsubuga/PharmaSpot/actions/workflows/security.yml/badge.svg?branch=main" alt="Security"></a>
<a href="https://github.com/drkNsubuga/PharmaSpot/releases/latest"><img src="https://img.shields.io/github/v/release/drkNsubuga/PharmaSpot?label=stable" alt="Stable version"></a>
<a href="https://github.com/drkNsubuga/PharmaSpot/releases"><img src="https://img.shields.io/github/downloads/drkNsubuga/PharmaSpot/total" alt="Downloads"></a>
<img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-1450e0" alt="Windows, macOS and Linux">
<a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-1450e0" alt="License: AGPL-3.0"></a>
<a href="https://github.com/drkNsubuga/PharmaSpot/stargazers"><img src="https://img.shields.io/github/stars/drkNsubuga/PharmaSpot?style=flat" alt="Stars"></a>
</p>

![Selling: products with batch, expiry and shelf on the left, the current sale on the right](docs/images/sell.png)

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

Version 2.0 is written from scratch. It installs beside 1.x and never touches its data. Moving your 1.x products and sales over is planned, but does not work yet.

## What 2.0 does

- **Sells fast.** Scan at any time, or search by name, strength or brand. A normal sale takes four actions.
- **Helps with expiry dates.** It tells you which batch to take first, and refuses to sell expired medicine.
- **Sells by box, strip or tablet,** and keeps one correct stock count.
- **Receives deliveries safely.** Staff count, the owner approves.
- **Keeps the owner in control.** Profit, refunds, large discounts and price changes need the owner's PIN.
- **Handles cash, mobile money and card,** refunds, sales on hold, cash-up and daily reports.
- **Survives power cuts.** An open sale comes back, and paying again never charges twice.
- **Backs up every day** and checks each copy. A restore can be undone.

| Stock | On a phone-sized screen | Payment |
|---|---|---|
| ![Stock list with batches and history](docs/images/stock.png) | ![Products on a small screen](docs/images/phone-products.png) | ![Payment on a small screen](docs/images/phone-payment.png) |

**Next:** import from 1.x and from spreadsheets, label printing, Swahili, French and Arabic, then Android and iPhone.

## Try it

There is no 2.0 download yet. To run it with sample products, you need [Node.js 24](https://nodejs.org) and [Rust](https://rustup.rs):

```sh
git clone https://github.com/drkNsubuga/PharmaSpot.git
cd PharmaSpot/apps/client
npm install
npm run demo
```

Open <http://127.0.0.1:4173>. The owner PIN is 2468.

For the desktop app, install the [Tauri requirements](https://v2.tauri.app/start/prerequisites/) and use `npm run tauri dev`.

## For developers

Built with [Rust](https://www.rust-lang.org), [SQLite](https://sqlite.org), [Tauri](https://tauri.app) and [Svelte](https://svelte.dev). [AGENTS.md](AGENTS.md) explains the code and its rules, for people and AI assistants. [docs/adr](docs/adr) explains why things are the way they are.

`npm run check` runs every test. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before you write code.

## Help and support

- Questions and ideas: [Discussions](https://github.com/drkNsubuga/PharmaSpot/discussions)
- Something is broken: [Issues](https://github.com/drkNsubuga/PharmaSpot/issues)
- A security problem: [report it privately](SECURITY.md)
- Support the work: [Ko-fi](https://ko-fi.com/drkNsubuga), [Patreon](https://patreon.com/drknsubuga) or [Buy Me a Coffee](https://buymeacoffee.com/drkNsubuga)

## Licence

Version 2.0 is free software under the [AGPL-3.0](LICENSE). Version 1.x stays under the MIT licence. It was adapted from [Store-POS](https://github.com/tngoman/Store-POS); 2.0 contains none of its code.
