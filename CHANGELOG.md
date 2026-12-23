# Changelog

What changed in each version of `public-rs`, newest first.

## 0.1.0 — 2026-12-23

The first version. It does what Public's Python SDK 0.2.2 does with a secret key.

### Added
- Accounts: holdings, history and tax lots.
- Prices, price charts, instruments and bonds.
- Options: end dates, contracts, Greeks and combined prices.
- Prediction markets: finding events, buying contracts and waiting for results.
- Orders: estimate, place, follow, cancel and replace, including spreads,
  automatic exits and short selling.
- Watching prices, and live updates about your orders.
- Experimental: sell all your shares of a stock, then sell it short.

### Know before you use it
- Placing orders has only been tested against a fake server.
- `PARITY.md` lists what works differently from Python.
