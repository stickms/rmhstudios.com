<!--
  GENERATED FILE — do not edit by hand.
  Source: lib/api/registry.ts. Regenerate with `pnpm docs:api`.
-->

# RMexcHange

17 endpoints. Paths are relative to `https://rmhstudios.com`.

| Endpoint | Scope | Summary |
| -------- | ----- | ------- |
| `GET /api/v1/exchange/markets` | `read:market` | List markets |
| `GET /api/v1/exchange/markets/{sym}/ticker` | `read:market` | Get a ticker |
| `GET /api/v1/exchange/markets/{sym}/book` | `read:market` | Get the order book |
| `GET /api/v1/exchange/markets/{sym}/trades` | `read:market` | List recent trades |
| `GET /api/v1/exchange/markets/{sym}/candles` | `read:market` | List candles |
| `GET /api/v1/exchange/index/{sym}/candles` | `read:market` | List index candles |
| `GET /api/v1/exchange/news` | `read:market` | List market news |
| `GET /api/v1/exchange/leaderboard` | `read:market` | Get the leaderboard |
| `GET /api/v1/exchange/seasons/current` | `read:market` | Get the current season |
| `GET /api/v1/exchange/firms` | `read:market` | List the market-making firms |
| `GET /api/v1/exchange/account` | `read:account` | Get your exchange account |
| `GET /api/v1/exchange/orders` | `read:account` | List your orders |
| `POST /api/v1/exchange/orders` | `trade:orders` | Place an order |
| `DELETE /api/v1/exchange/orders` | `trade:orders` | Cancel all your orders |
| `DELETE /api/v1/exchange/orders/{id}` | `trade:orders` | Cancel an order |
| `GET /api/v1/exchange/fills` | `read:account` | List your fills |
| `POST /api/v1/exchange/stream-token` | `read:account` | Get a stream token |

## Reference

### `GET /api/v1/exchange/markets`

Every instrument, its kind and sector, tick size, quantity decimals, and whether its session is open with the time it next changes (`nextChange`, null for 24/7 crypto). Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `listExchangeMarkets`

**Example response** (`200`)

```json
[
  {
    "symbol": "PEAR",
    "name": "Pear Computer",
    "kind": "stock",
    "sector": "tech",
    "tickSize": "0.01",
    "qtyDecimals": 0,
    "status": "open",
    "nextChange": 1796337600000
  }
]
```

### `GET /api/v1/exchange/markets/{sym}/ticker`

Last price, best bid and ask with sizes, and the session's high, low, volume and change. Price fields are null when there has been no trade or the side is empty. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `getExchangeTicker`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `sym` | path | string | yes | The symbol, e.g. `PEAR`. |

**Example response** (`200`)

```json
{
  "symbol": "PEAR",
  "last": "182.44",
  "bid": "182.44",
  "ask": "182.45",
  "bidSize": "150",
  "askSize": "80",
  "sessionOpen": true,
  "high": "183.10",
  "low": "179.80",
  "volume": "1200000",
  "change": "2.29",
  "changePct": "1.27",
  "ts": 1796330000000
}
```

### `GET /api/v1/exchange/markets/{sym}/book`

Aggregated price levels, best first, as `[price, quantity]`. `seq` matches the stream's `book:<SYM>` channel. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `getExchangeBook`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `sym` | path | string | yes | The symbol, e.g. `PEAR`. |
| `depth` | query | integer | no | Levels per side, 1-100 (default 20). |

**Example response** (`200`)

```json
{
  "seq": 918273,
  "ts": 1796330000000,
  "bids": [
    [
      "182.44",
      "150"
    ]
  ],
  "asks": [
    [
      "182.45",
      "80"
    ]
  ]
}
```

### `GET /api/v1/exchange/markets/{sym}/trades`

The public tape, newest first. `aggressor` is the taker's side. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `listExchangeTrades`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `sym` | path | string | yes | The symbol, e.g. `PEAR`. |
| `limit` | query | integer | no | At most this many, 1-1000 (default 100). |
| `before` | query | string | no | Only trades with a lower id than this. |

**Example response** (`200`)

```json
[
  {
    "id": "5521",
    "px": "182.44",
    "qty": "10",
    "aggressor": "buy",
    "ts": 1796330000000
  }
]
```

### `GET /api/v1/exchange/markets/{sym}/candles`

OHLCV bars, `t` being the bar's open time. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `listExchangeCandles`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `sym` | path | string | yes | The symbol, e.g. `PEAR`. |
| `interval` | query | string | yes | `1s`, `5s`, `15s`, `1m`, `5m`, `15m`, `1h` or `1d`. Sub-minute bars are not stored: they reach back only 2 hours (`1s`), 6 hours (`5s`) or 12 hours (`15s`), and an interval with no trade has no bar. |
| `from` | query | string | no | Bars opening at or after this time (epoch ms or ISO 8601). |
| `to` | query | string | no | Bars opening before this time (epoch ms or ISO 8601). |
| `limit` | query | integer | no | At most this many bars, 1-1000. |

**Example response** (`200`)

```json
[
  {
    "t": 1796329980000,
    "o": "182.30",
    "h": "182.50",
    "l": "182.20",
    "c": "182.44",
    "v": "1800"
  }
]
```

### `GET /api/v1/exchange/index/{sym}/candles`

OHLCV bars of a computed, non-tradable index. The one index is `RMH20`, equal-weighted across the 20 stocks, base 1000 at season start. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `listExchangeIndexCandles`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `sym` | path | string | yes | The index, `RMH20`. |
| `interval` | query | string | yes | `1s`, `5s`, `15s`, `1m`, `5m`, `15m`, `1h` or `1d`. Sub-minute bars are not stored: they reach back only 2 hours (`1s`), 6 hours (`5s`) or 12 hours (`15s`), and an interval with no trade has no bar. |
| `from` | query | string | no | Bars opening at or after this time (epoch ms or ISO 8601). |
| `to` | query | string | no | Bars opening before this time (epoch ms or ISO 8601). |
| `limit` | query | integer | no | At most this many bars, 1-1000. |

**Example response** (`200`)

```json
[
  {
    "t": 1796329980000,
    "o": "182.30",
    "h": "182.50",
    "l": "182.20",
    "c": "182.44",
    "v": "1800"
  }
]
```

### `GET /api/v1/exchange/news`

Headlines, newest first. `symbols` is empty for market-wide news. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `listExchangeNews`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `symbol` | query | string | no | Only news about this symbol. |
| `limit` | query | integer | no | At most this many, 1-200. |
| `before` | query | string | no | Only items with a lower id than this. |

**Example response** (`200`)

```json
[
  {
    "id": "77",
    "ts": 1796330000000,
    "symbols": [
      "PFZL"
    ],
    "headline": "Pfizzle drug trial fails"
  }
]
```

### `GET /api/v1/exchange/leaderboard`

Members ranked by percentage return in a season (members with at least one trade; the market-making firms and the simulated background traders do not appear). Members are shown by display name and handle, never by account id, and members who turned leaderboards off are left out. `returnPct` and `equity` are decimal strings. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `getExchangeLeaderboard`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `season` | query | string | no | A season id (default: the current season). |

**Example response** (`200`)

```json
[
  {
    "rank": 1,
    "name": "Ada",
    "handle": "ada",
    "returnPct": "4.22",
    "equity": "104220.18"
  }
]
```

### `GET /api/v1/exchange/seasons/current`

The running season. Accounts reset to 100,000 RMHUSD when it ends. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `getExchangeSeason`

**Example response** (`200`)

```json
{
  "id": "3",
  "startsAt": 1796097600000,
  "endsAt": 1798776000000
}
```

### `GET /api/v1/exchange/firms`

The five market-making firms' public stats: instruments quoted, equity, P&L for the day and season, volume, `marketSharePct` of season notional and `avgSpreadBp`. Published 15 minutes late (`asOf`) so they cannot leak the hidden value; positions are never published. Empty for the first 15 minutes after the exchange starts. Also answers without a key or session, at a lower per-address limit. Prices and quantities are decimal strings.

**Scope:** `read:market` · **Success:** `200` · **Operation id:** `listExchangeFirms`

**Example response** (`200`)

```json
[
  {
    "id": "rmh-river",
    "name": "RMH River Trading",
    "instruments": [
      "PEAR",
      "RMHC"
    ],
    "equity": "25210400.00",
    "pnlDay": "1830.55",
    "pnlSeason": "210400.00",
    "volume": "8800211.40",
    "marketSharePct": "22.41",
    "avgSpreadBp": "3.10",
    "asOf": 1796330000000
  }
]
```

### `GET /api/v1/exchange/account`

Your cash (including `reserved`, held by open orders), equity (cash plus every position at its last price; a short counts negative), positions with unrealized and realized P&L, the season, and your fee tier: `feeTier` (0-3) from `volume30d`, your traded notional over the last 30 days, and `nextTierAt`, the volume that reaches the next tier (null at Tier 3). Shorts have a negative `qty` and `side: short`, the cash `locked` as their collateral, and `buyInPx`, the estimated price at which they would be bought in. `marginUsed` is all locked collateral, `available` your free cash, `shortValue` the shorts’ market value and `maintenance` the equity they need (30% of `shortValue`); `marginStatus` is `none`, `ok`, `warning` (equity under 1.5 x maintenance) or `buy_in`. `borrowFees` is what your shorts paid this season at `borrowRatePct` a day, and `lastBuyIn` your latest forced cover. The account opens on the first call. RMHUSD is play money: it never converts to coins or anything else.

**Scope:** `read:account` · **Success:** `200` · **Operation id:** `getExchangeAccount`

**Example response** (`200`)

```json
{
  "cash": "100190.20",
  "reserved": "0.00",
  "equity": "108409.20",
  "marginUsed": "1371.00",
  "available": "98819.20",
  "shortValue": "903.00",
  "maintenance": "270.90",
  "marginStatus": "ok",
  "realizedPnl": "42.10",
  "borrowFees": "0.36",
  "borrowRatePct": "0.0200",
  "lastBuyIn": null,
  "positions": [
    {
      "symbol": "PEAR",
      "qty": "50",
      "side": "long",
      "avgPx": "180.10",
      "last": "182.44",
      "unrealizedPnl": "117.00",
      "realizedPnl": "42.10",
      "locked": "0.00",
      "buyInPx": null
    },
    {
      "symbol": "MHRD",
      "qty": "-2",
      "side": "short",
      "avgPx": "457.00",
      "last": "451.50",
      "unrealizedPnl": "11.00",
      "realizedPnl": "0.00",
      "locked": "1371.00",
      "buyInPx": "42043.15"
    }
  ],
  "season": {
    "id": "3",
    "startsAt": 1796097600000,
    "endsAt": 1798776000000
  },
  "feeTier": 0,
  "volume30d": "9005.00",
  "nextTierAt": "1000000.00"
}
```

### `GET /api/v1/exchange/orders`

Your orders, newest first: open ones only by default, every one with `status=all`.

**Scope:** `read:account` · **Success:** `200` · **Operation id:** `listExchangeOrders`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `status` | query | string | no | `open` (default) or `all`. |
| `symbol` | query | string | no | Only orders in this symbol. |
| `limit` | query | integer | no | At most this many, 1-500. |

**Example response** (`200`)

```json
[
  {
    "id": "4411",
    "clientOrderId": null,
    "symbol": "PEAR",
    "side": "buy",
    "type": "limit",
    "price": "182.40",
    "qty": "50",
    "filledQty": "0",
    "tif": "gtc",
    "postOnly": true,
    "status": "open",
    "createdAt": 1796330000000,
    "updatedAt": 1796330000000
  }
]
```

### `POST /api/v1/exchange/orders`

A limit order (with `price`) or a market order (without). Buys reserve cash at the limit price; sells reserve the position. A sell larger than your free holding sells what you hold first and shorts the rest: a short needs initial margin of 150% of its value, its proceeds plus 50% from free cash, held while the order is open and locked as collateral once it fills. A buy covers a short first and may spend that collateral. Below maintenance (equity under 30% of your shorts’ value) the exchange cancels your open orders and buys your shorts back at market (`clientOrderId` `buy-in`); shorts pay a small daily borrow fee. `postOnly` limit orders are refused with `post_only_would_cross` instead of taking. Refusals keep the exchange’s codes: `insufficient_funds`, `insufficient_margin` (not enough free cash for a short’s initial margin), `insufficient_position`, `market_closed` (market orders while a stock session is closed), `unknown_symbol`, `invalid_qty`, `invalid_price`.

**Scope:** `trade:orders` · **Success:** `200` · **Idempotent:** accepts `Idempotency-Key` · **Operation id:** `placeExchangeOrder`

**Request body** (`application/json`)

| Field | Type | Required | Description |
| ----- | ---- | -------- | ----------- |
| `symbol` | `string` | yes | e.g. `PEAR`. |
| `side` | `string` | yes | `buy` or `sell`. |
| `type` | `string` | yes | `limit` or `market`. |
| `qty` | `string` | yes | Decimal string, up to the market’s `qtyDecimals`. |
| `price` | `string` | no | Decimal string; required for `limit`, refused for `market`. |
| `tif` | `string` | yes | `gtc`, `ioc` or `day`. |
| `postOnly` | `boolean` | no | Refuse the order if it would take liquidity. |
| `clientOrderId` | `string` | no | Your own id for the order, up to 64 characters. |

```json
{
  "symbol": "PEAR",
  "side": "buy",
  "type": "limit",
  "qty": "50",
  "price": "182.40",
  "tif": "gtc",
  "postOnly": true
}
```

**Example response** (`200`)

```json
{
  "id": "4411",
  "clientOrderId": null,
  "symbol": "PEAR",
  "side": "buy",
  "type": "limit",
  "price": "182.40",
  "qty": "50",
  "filledQty": "0",
  "tif": "gtc",
  "postOnly": true,
  "status": "open",
  "createdAt": 1796330000000,
  "updatedAt": 1796330000000
}
```

### `DELETE /api/v1/exchange/orders`

Cancels every open order of yours, or only those in `symbol`, and says how many.

**Scope:** `trade:orders` · **Success:** `200` · **Operation id:** `cancelAllExchangeOrders`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `symbol` | query | string | no | Only orders in this symbol. |

**Example response** (`200`)

```json
{
  "cancelled": 3
}
```

### `DELETE /api/v1/exchange/orders/{id}`

Cancels one of your open orders and returns it. `not_found` when it is not yours or no longer open.

**Scope:** `trade:orders` · **Success:** `200` · **Operation id:** `cancelExchangeOrder`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `id` | path | string | yes | The order id. |

**Example response** (`200`)

```json
{
  "id": "4411",
  "clientOrderId": null,
  "symbol": "PEAR",
  "side": "buy",
  "type": "limit",
  "price": "182.40",
  "qty": "50",
  "filledQty": "0",
  "tif": "gtc",
  "postOnly": true,
  "status": "cancelled",
  "createdAt": 1796330000000,
  "updatedAt": 1796330000000
}
```

### `GET /api/v1/exchange/fills`

Your fills, newest first, with the fee charged and whether you were `maker` or `taker`.

**Scope:** `read:account` · **Success:** `200` · **Operation id:** `listExchangeFills`

| Parameter | In | Type | Required | Description |
| --------- | -- | ---- | -------- | ----------- |
| `symbol` | query | string | no | Only fills in this symbol. |
| `limit` | query | integer | no | At most this many, 1-500. |
| `before` | query | string | no | Only fills with a lower id than this. |

**Example response** (`200`)

```json
[
  {
    "id": "901",
    "orderId": "4411",
    "symbol": "PEAR",
    "side": "buy",
    "px": "182.40",
    "qty": "50",
    "fee": "0.20",
    "liquidity": "taker",
    "ts": 1796330000000
  }
]
```

### `POST /api/v1/exchange/stream-token`

A token for the private channels (`orders`, `fills`, `account`) of the WebSocket at `wss://rmhstudios.com/exchange-ws/v1/stream`: send `{"op":"auth","token":"…"}` after connecting. It expires after 5 minutes (`exp`, Unix seconds); public channels need none.

**Scope:** `read:account` · **Success:** `200` · **Operation id:** `createExchangeStreamToken`

**Example response** (`200`)

```json
{
  "token": "eyJ1c2VySWQiOiJja191c2VyMTIzIiwiZXhwIjoxNzk2MzMwMzAwfQ.c2lnbmF0dXJl",
  "exp": 1796330300
}
```
