# Contributing

Thank you for helping. Reports from real pharmacies are worth the most.

## Reports and ideas

Search the [issues](https://github.com/drkNsubuga/PharmaSpot/issues) first, then open one. Say whether you use 1.x or 2.0. For a security problem, follow [SECURITY.md](SECURITY.md) instead.

## Languages

Do you speak Swahili, French or Arabic, and do you know a pharmacy? Please read the texts in [the app](apps/client/src/lib/texts) or on the screen, and open an issue with what sounds wrong. Texts about expiry, refunds and throwing medicine away matter most.

## Code

**Ask in an issue before you start.** Outside code needs a signed contributor agreement, because the same core will also be used in paid modules. That agreement is not ready yet, so we cannot merge outside code today. We will announce it in [Discussions](https://github.com/drkNsubuga/PharmaSpot/discussions).

1. Read [AGENTS.md](AGENTS.md). Its rules are strict, above all: never copy anything from 1.x.
2. In `apps/client`, run `npm install`, then `npm run check`. It must pass before and after your change. The screen tests need Google Chrome.
3. Add a test that fails without your change.
4. Open a pull request against `main`. Fixes for 1.x go to the `1.x` branch, which takes security fixes only.

Everyone here follows the [Code of Conduct](CODE_OF_CONDUCT.md).
