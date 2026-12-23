# How this differs from Public's Python SDK

Compared with `publicdotcom-py` v0.2.2. `parity/functions.toml` pairs every
public Python function with its Rust match, or says why there isn't one.
`tests/it/parity.rs` replays recorded cases to check that both send the same
messages, that Rust can read every field Python can, and that both cope with the
same missing fields. Everything below is
different on purpose.

## Orders

| | Python | Here |
|---|---|---|
| Extra decimals | Rounds: a price of `0.1234` becomes `0.12`, and a coin quantity of `0.0000012` becomes `0.00000` | Sends them unchanged; Public decides |
| Expiry without a time zone | Checked as if UTC, then sent as if local time | Can't happen: expiry is always a UTC time |
| Expiry in the past | Sent | Refused before sending |
| Connection drops while ordering | An ordinary error | `Error::Unconfirmed` with the ID: the order may exist |
| A refusal after an unclear try | Looks like no order exists | Also `Unconfirmed` |
| Waiting for a fill on a rejected order | Keeps waiting | Stops with `Error::OrderEnded` |
| `REPLACED` in live updates | `is_final` says the order isn't over | It is over, as everywhere else |
| Waiting on an ID that is never found | Keeps waiting | `Error::NotFound` after a minute |
| Partly filled while waiting | Calls your function | Use `PlacedOrder::watch` |
| Limit order without a price | Checked when it runs | Doesn't compile |
| Option symbols with a digit, such as `AAPL1` | Refused | Accepted |

## Everything else

| | Python | Here |
|---|---|---|
| Words Public adds later | Some become `UNKNOWN` | Kept as `Other("THE_WORD")` |
| An empty (`null`) order status, trade status or event frequency | Becomes `UNKNOWN` | An error, so you never guess whether an order filled |
| An order that doesn't say how long it stays open | An error | `time_in_force` is `None` |
| An answer without `quotes` or `orders` | Looks like an empty list | An error |
| Price watching | Calls your function | A loop: `next().await` |
| Trouble while watching prices | Reported after 10 failures | Same, but a refusal that won't fix itself is reported at once |
| Live updates when sign-in briefly fails | Stops | Tries again |
| A live message that can't be read | Only logged | `LiveUpdate::Unreadable`, so you know to reload |
| Sell, then short (experimental) | Checks the short order after selling | Checks it before selling |
| Another account | `account_id` on each function | `client.with_account(id)` |

## Left out

- Logging in with a Public account (OAuth). Use your own secret key.
- A second, blocking copy of the client.
- Old names Python keeps for older programs, such as `get_order_v2`.
- Placing trailing stops. Python can't either; both can read them.

## What this comparison can't show

It proves both libraries send the same thing, not that Public accepts it. A
mistake in Python that was copied here wouldn't show up.
