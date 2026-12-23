"""Records what the Python SDK sends and can read, for the Rust tests to compare.

Run from the repository root:

    uv run --no-project --python 3.12 \
        --with pydantic,requests,httpx,websockets,python-dotenv,typing-extensions \
        python parity/record.py

It never contacts Public and never writes to the submodule. Add --check to fail
instead of saving when a recording would change.
"""

import asyncio
import copy
import inspect
import json
import logging
import re
import sys
import tomllib
import typing
from datetime import date, datetime, timedelta, timezone
from decimal import Decimal as D
from enum import Enum
from pathlib import Path

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "publicdotcom-py" / "src"))

import httpx
from pydantic import BaseModel

import public_api_sdk as sdk
from public_api_sdk import (
    AsyncPublicApiClient,
    AsyncPublicApiClientConfiguration,
    ApiKeyAuthConfig,
    InstrumentType as Kind,
    LegInstrumentType,
    OpenCloseIndicator as OC,
    OptionType,
    OrderInstrument,
    OrderSide as Side,
    OrderType as OT,
    TimeInForce,
)
from public_api_sdk.stream_common import build_stream_url

FIXTURES = ROOT / "tests" / "fixtures" / "parity"
ID = "0d2abd8d-3625-4c83-a806-98abf35567cc"
OTHER_ID = "7c9e6679-7425-40de-944b-e07fc1f90ae7"
LATER = (datetime.now(timezone.utc) + timedelta(days=30)).replace(microsecond=0)
START = datetime(2026, 12, 1, 9, 30, tzinfo=timezone.utc)
END = datetime(2026, 12, 20, 16, 0, tzinfo=timezone.utc)

AAPL = OrderInstrument(symbol="AAPL", type=Kind.EQUITY)
BTC = OrderInstrument(symbol="BTC", type=Kind.CRYPTO)
CALL = OrderInstrument(symbol="AAPL261218C00190000", type=Kind.OPTION)
EVENT = OrderInstrument(symbol="KXBTC15M-26DEC23-T100", type=Kind.EVENTCONTRACT)
CALL_190, CALL_195 = "AAPL261218C00190000", "AAPL261218C00195000"
PUT_190, PUT_185 = "AAPL261218P00190000", "AAPL261218P00185000"
DAY = sdk.OrderExpirationRequest(time_in_force=TimeInForce.DAY)
UNTIL_LATER = sdk.OrderExpirationRequest(
    time_in_force=TimeInForce.GTD, expiration_time=LATER
)


def order(instrument=AAPL, side=Side.BUY, kind=OT.MARKET, expiration=DAY, **more):
    return sdk.OrderRequest(
        order_id=ID,
        instrument=instrument,
        order_side=side,
        order_type=kind,
        expiration=expiration,
        **more,
    )


def estimate(instrument=AAPL, side=Side.BUY, kind=OT.MARKET, expiration=DAY, **more):
    return sdk.PreflightRequest(
        instrument=instrument,
        order_side=side,
        order_type=kind,
        expiration=expiration,
        **more,
    )


def leg(symbol, kind, side, open_close, ratio):
    return sdk.OrderLegRequest(
        instrument=sdk.LegInstrument(symbol=symbol, type=kind),
        side=side,
        open_close_indicator=open_close,
        ratio_quantity=ratio,
    )


def covered_call():
    return [
        leg("AAPL", LegInstrumentType.EQUITY, Side.BUY, None, 100),
        leg(CALL_190, LegInstrumentType.OPTION, Side.SELL, OC.OPEN, 1),
    ]


def event_contract(ask):
    return sdk.EventContract(symbol=EVENT.symbol, ask=ask)


def replacement(**more):
    return sdk.CancelAndReplaceRequest(
        order_id=ID, request_id=OTHER_ID, expiration=DAY, **more
    )


LOTS = [sdk.GatewayTaxLotMatchingInstruction(tax_lot_id="lot-1", quantity="2.5")]
PROFIT = sdk.TakeProfit(limit_price=D("250"))
LOSS = sdk.StopLoss(stop_price=D("200"), limit_price=D("199.5"))
SHORT = {"symbol": " aapl ", "quantity": D("5")}
STRIKES = {"symbol": "AAPL", "expiration_date": "2026-12-18", "quantity": 1}
EACH = [sdk.TradingPermission.BUY_AND_SELL, sdk.TradingPermission.LIQUIDATION_ONLY]

CASES = {
    "accounts": lambda c: c.get_accounts(),
    "portfolio": lambda c: c.get_portfolio(),
    "quotes": lambda c: c.get_quotes([AAPL, BTC]),
    "instruments": lambda c: c.get_all_instruments(),
    "instruments_filtered": lambda c: c.get_all_instruments(
        sdk.InstrumentsRequest(
            type_filter=[Kind.EQUITY, Kind.CRYPTO],
            trading_filter=EACH,
            fractional_trading_filter=EACH,
            option_trading_filter=EACH,
            option_spread_trading_filter=EACH,
        )
    ),
    "instrument": lambda c: c.get_instrument("BRK.B", Kind.EQUITY),
    "bonds": lambda c: c.search_bonds(),
    "bonds_filtered": lambda c: c.search_bonds(
        sdk.BondSearchRequest(
            page_number=2,
            page_size=50,
            sort_property="maturityDate",
            sort_direction=sdk.SortDirection.DESC,
            issuer="Apple Inc",
            issuer_symbol=["AAPL", "MSFT"],
            bond_status=[sdk.BondStatus.OUTSTANDING],
            bond_type=[sdk.BondType.CORPORATE, sdk.BondType.TREASURY],
            treasury_subtype=[sdk.TreasurySubtype.BILL],
            rating=[sdk.BondRating("AA+"), sdk.BondRating("BBB-")],
            rating_category=sdk.RatingCategory.INVESTMENT_GRADE,
            sp_outlook=[sdk.SpOutlook.STABLE],
            sp_creditwatch=[sdk.SpCreditwatch.POSITIVE],
            coupon_frequency=[sdk.CouponFrequency.SEMI_ANNUAL],
            min_coupon=D("1.5"),
            max_coupon=D("6"),
            min_maturity_date=date(2027, 1, 1),
            max_maturity_date=date(2030, 1, 1),
            min_current_yield=D("2"),
            max_current_yield=D("7.25"),
            min_par_value=D("1000"),
            max_par_value=D("5000"),
            min_liquidity_rating=D("1"),
            max_liquidity_rating=D("5"),
            liquidity_rating=[D("3"), D("4")],
            callable=False,
            perpetual=False,
            partial_par=True,
        )
    ),
    "bond_details": lambda c: c.get_bond_details("912810TM0-BOND"),
    "tax_lots": lambda c: c.get_unrealized_tax_lots(),
    "tax_lots_symbol": lambda c: c.get_unrealized_tax_lots_for_symbol("AAPL"),
    "tax_lots_symbol_price": lambda c: c.get_unrealized_tax_lots_for_symbol(
        "AAPL", price="201.5"
    ),
    "tax_lots_csv": lambda c: c.get_unrealized_tax_lots_csv(),
    "history": lambda c: c.get_history(),
    "history_filtered": lambda c: c.get_history(
        sdk.HistoryRequest(start=START, end=END, page_size=25, next_token="a+b/c=")
    ),
    "bars": lambda c: c.get_bars("AAPL", sdk.BarPeriod.DAY),
    "bars_all_options": lambda c: c.get_bars(
        "BTC",
        sdk.BarPeriod.SINCE_PURCHASE,
        instrument_type=Kind.CRYPTO,
        aggregation=sdk.BarAggregation.ONE_DAY,
        purchase_date="2026-01-05",
        trading_session_toggle=sdk.TradingSessionToggle.ALL_SESSIONS,
        ipo_date="2020-12-10",
    ),
    "event_bars": lambda c: c.get_event_contract_bars(
        "KXBTC15M-26DEC23", sdk.EventContractBarPeriod.DAY, ["A-T1", " A-T2 "]
    ),
    "option_expirations": lambda c: c.get_option_expirations(
        sdk.OptionExpirationsRequest(instrument=AAPL)
    ),
    "option_chain": lambda c: c.get_option_chain(
        sdk.OptionChainRequest(instrument=AAPL, expiration_date="2026-12-18")
    ),
    "option_greeks": lambda c: c.get_option_greeks([CALL_190, PUT_190]),
    "option_greek": lambda c: c.get_option_greek(CALL_190),
    "strategy_quote": lambda c: c.get_strategy_quote(
        sdk.StrategyQuoteRequest(
            base_symbol="AAPL",
            option_legs=[
                sdk.StrategyOrderLeg(
                    symbol=CALL_190,
                    side=Side.SELL,
                    open_close_indicator=OC.OPEN,
                    ratio_quantity=1,
                )
            ],
            equity_leg=sdk.StrategyOrderLeg(
                symbol="AAPL", side=Side.BUY, ratio_quantity=100
            ),
        )
    ),
    "event_categories": lambda c: c.get_event_categories(),
    "event_summary": lambda c: c.get_event_summary(),
    "event_summary_filtered": lambda c: c.get_event_summary(
        sdk.EventSummaryRequest(
            sorting_mode=sdk.EventSortingMode.RECENTLY_ADDED,
            category="Crypto",
            subcategory="BTC",
            next_token="next",
            display_resolved_events=True,
            created_within_days=7,
            filters=sdk.EventSummaryFilters(
                event_symbols=["KXBTC15M-26DEC23"],
                frequencies=[sdk.EventFrequency.ONE_HOUR, sdk.EventFrequency.ONE_DAY],
                resolution_time_start=START,
                resolution_time_end=END,
            ),
        )
    ),
    "event_details": lambda c: c.get_event_details("KXBTC15M-26DEC23"),
    "event_details_short": lambda c: c.get_event_details(
        "KXBTC15M-26DEC23", include_all_outcomes=False
    ),
    "current_event": lambda c: c.get_current_event("kxbtc15m", category="Crypto"),
    "settlement": lambda c: c.wait_for_settlement("KXBTC15M-26DEC23", timeout=0),
    "estimate_market": lambda c: c.perform_preflight_calculation(
        estimate(quantity=D("10"))
    ),
    "estimate_amount": lambda c: c.perform_preflight_calculation(
        estimate(amount=D("100.5"))
    ),
    "estimate_everything": lambda c: c.perform_preflight_calculation(
        estimate(
            side=Side.SELL,
            kind=OT.STOP_LIMIT,
            expiration=UNTIL_LATER,
            quantity=D("2.5"),
            limit_price=D("200"),
            stop_price=D("201.5"),
            open_close_indicator=OC.CLOSE,
            equity_market_session=sdk.EquityMarketSession.EXTENDED,
            validate_order=False,
            tax_lot_matching_instructions=LOTS,
        )
    ),
    "estimate_short": lambda c: c.preflight_short_order(**SHORT),
    "estimate_multileg": lambda c: c.perform_multi_leg_preflight_calculation(
        sdk.PreflightMultiLegRequest(
            order_type=OT.LIMIT,
            expiration=UNTIL_LATER,
            quantity=2,
            limit_price=D("185.25"),
            legs=covered_call(),
            equity_market_session=sdk.EquityMarketSession.CORE,
            validate_order=False,
        )
    ),
    "estimate_call_credit": lambda c: c.preflight_call_credit_spread(
        CALL_190, CALL_195, 1, D("2.5")
    ),
    "estimate_call_debit": lambda c: c.preflight_call_debit_spread(
        CALL_195, CALL_190, 1, D("2.5")
    ),
    "estimate_put_credit": lambda c: c.preflight_put_credit_spread(
        PUT_190, PUT_185, 1, D("2.5")
    ),
    "estimate_put_debit": lambda c: c.preflight_put_debit_spread(
        PUT_185, PUT_190, 1, D("2.5")
    ),
    "place_call_credit": lambda c: c.place_call_credit_spread(
        CALL_190, CALL_195, 3, D("2.5"), order_id=ID
    ),
    "place_call_debit": lambda c: c.place_call_debit_spread(
        CALL_195, CALL_190, 3, D("2.5"), order_id=ID
    ),
    "place_put_credit": lambda c: c.place_put_credit_spread(
        PUT_190, PUT_185, 3, D("2.5"), order_id=ID
    ),
    "place_put_debit": lambda c: c.place_put_debit_spread(
        PUT_185,
        PUT_190,
        3,
        D("2.5"),
        order_id=ID,
        time_in_force=TimeInForce.GTD,
        expiration_time=LATER,
    ),
    "strikes_credit": lambda c: c.strategy_preflight.credit_spread(
        option_type=OptionType.CALL,
        sell_strike=D("190"),
        buy_strike=D("195"),
        limit_price=D("2.5"),
        **STRIKES,
    ),
    "strikes_debit": lambda c: c.strategy_preflight.debit_spread(
        option_type=OptionType.PUT,
        buy_strike=D("190"),
        sell_strike=D("185.5"),
        limit_price=D("3"),
        **STRIKES,
    ),
    "estimate_event": lambda c: c.preflight_buy_event_contract(
        event_contract(D("0.431")), 10
    ),
    "buy_event": lambda c: c.buy_event_contract(
        event_contract(D("0.43")), 10, order_id=ID
    ),
    "buy_event_at": lambda c: c.buy_event_contract(
        EVENT.symbol, 3, limit_price=D("0.5"), order_id=ID
    ),
    "place_market": lambda c: c.place_order(order(quantity=D("10"))),
    "place_amount": lambda c: c.place_order(order(amount=D("100"))),
    "place_limit_until_later": lambda c: c.place_order(
        order(
            kind=OT.LIMIT,
            expiration=UNTIL_LATER,
            quantity=D("1"),
            limit_price=D("227.5"),
            equity_market_session=sdk.EquityMarketSession.TWENTY_FOUR_HOURS,
            use_margin=False,
        )
    ),
    "place_stop": lambda c: c.place_order(
        order(side=Side.SELL, kind=OT.STOP, quantity=D("1"), stop_price=D("200"))
    ),
    "place_stop_limit": lambda c: c.place_order(
        order(
            side=Side.SELL,
            kind=OT.STOP_LIMIT,
            quantity=D("1"),
            stop_price=D("200"),
            limit_price=D("199"),
        )
    ),
    "place_market_on_close": lambda c: c.place_order(
        order(kind=OT.MARKET_ON_CLOSE, quantity=D("1"))
    ),
    "place_limit_on_close": lambda c: c.place_order(
        order(kind=OT.LIMIT_ON_CLOSE, quantity=D("1"), limit_price=D("200"))
    ),
    "place_option": lambda c: c.place_order(
        order(
            CALL,
            kind=OT.LIMIT,
            quantity=D("1"),
            limit_price=D("2.5"),
            open_close_indicator=OC.OPEN,
        )
    ),
    "place_coin": lambda c: c.place_order(order(BTC, quantity=D("0.12345"))),
    "place_event": lambda c: c.place_order(
        order(EVENT, kind=OT.LIMIT, quantity=D("2"), limit_price=D("0.44"))
    ),
    "place_tax_lots": lambda c: c.place_order(
        order(
            side=Side.SELL, quantity=D("2.5"), tax_lot_matching_instructions=LOTS
        )
    ),
    "place_bracket": lambda c: c.place_order(
        order(
            kind=OT.LIMIT,
            quantity=D("2"),
            limit_price=D("220"),
            order_class=sdk.OrderClass.BRACKET,
            take_profit=PROFIT,
            stop_loss=LOSS,
        )
    ),
    "place_oco": lambda c: c.place_order(
        order(
            side=Side.SELL,
            kind=OT.LIMIT,
            quantity=D("2"),
            limit_price=D("250"),
            order_class=sdk.OrderClass.OCO,
            take_profit=PROFIT,
            stop_loss=sdk.StopLoss(stop_price=D("200")),
        )
    ),
    "place_oto": lambda c: c.place_order(
        order(quantity=D("2"), order_class=sdk.OrderClass.OTO, take_profit=PROFIT)
    ),
    "place_short": lambda c: c.place_short_order(
        **SHORT, order_id=ID, order_type=OT.LIMIT, limit_price=D("230")
    ),
    "place_multileg": lambda c: c.place_multileg_order(
        sdk.MultilegOrderRequest(
            order_id=ID,
            quantity=2,
            type=OT.LIMIT,
            limit_price=D("185.25"),
            expiration=DAY,
            legs=covered_call(),
            use_margin=True,
        )
    ),
    "get_order": lambda c: c.get_order(ID),
    "search_orders": lambda c: c.search_orders(),
    "search_orders_filtered": lambda c: c.search_orders(
        sdk.OrderSearchRequest(
            status=sdk.OrderStatus.FILLED,
            created_after=START,
            created_before=END,
            instruments=[AAPL, BTC],
            side=Side.SELL,
            open_close_indicator=OC.CLOSE,
            security_type=Kind.EQUITY,
        )
    ),
    "cancel_order": lambda c: c.cancel_order(ID),
    "replace_order": lambda c: c.cancel_and_replace_order(
        replacement(
            order_type=OT.STOP_LIMIT,
            quantity=D("3"),
            limit_price=D("228"),
            stop_price=D("229.5"),
        )
    ),
    "replace_order_amount": lambda c: c.cancel_and_replace_order(
        replacement(order_type=OT.MARKET, amount=D("50"))
    ),
    "flatten": lambda c: c.flatten_and_go_short("AAPL", D("5")),
}

REQUEST_MODELS = [
    sdk.HistoryRequest,
    sdk.InstrumentsRequest,
    sdk.BondSearchRequest,
    sdk.EventSummaryRequest,
    sdk.EventSummaryFilters,
    sdk.StrategyQuoteRequest,
    sdk.StrategyOrderLeg,
    sdk.MultilegOrderRequest,
    sdk.PreflightMultiLegRequest,
    sdk.OrderLegRequest,
    sdk.PreflightRequest,
    sdk.OrderRequest,
    sdk.OrderExpirationRequest,
    sdk.CancelAndReplaceRequest,
    sdk.GatewayTaxLotMatchingInstruction,
    sdk.TakeProfit,
    sdk.StopLoss,
    sdk.OrderSearchRequest,
    sdk.OptionChainRequest,
    sdk.OptionExpirationsRequest,
]

ANSWERS = {
    "Account": sdk.Account,
    "Portfolio": sdk.Portfolio,
    "Quote": sdk.Quote,
    "TaxLotSummary": sdk.UnrealizedLotsSummaryResponse,
    "TaxLotDetails": sdk.UnrealizedLotsDetailResponse,
    "TaxLotFile": sdk.Base64File,
    "HistoryPage": sdk.HistoryResponsePage,
    "InstrumentInfo": sdk.Instrument,
    "BondPage": sdk.BondSearchResponsePage,
    "Bond": sdk.BondDetailsResponse,
    "OptionExpirations": sdk.OptionExpirationsResponse,
    "OptionChain": sdk.OptionChainResponse,
    "OptionGreeks": sdk.OptionGreeks,
    "StrategyQuote": sdk.StrategyQuoteDto,
    "Bars": sdk.BarsResponse,
    "EventCharts": sdk.EventContractChartsResponse,
    "EventCategory": sdk.EventCategory,
    "EventPage": sdk.EventSummaryPage,
    "EventDetails": sdk.EventDetails,
    "OrderEstimate": sdk.PreflightResponse,
    "MultiLegEstimate": sdk.PreflightMultiLegResponse,
    "Order": sdk.OrderV2,
    "LiveOrder": sdk.StreamOrder,
    "LiveTrade": sdk.StreamTrade,
}

COMPARED_CLASSES = [
    sdk.AsyncPublicApiClient,
    sdk.AsyncStrategyPreflight,
    sdk.AsyncPriceStream,
    sdk.AsyncNewOrder,
    sdk.AccountStream,
    sdk.AsyncAccountStream,
]


async def first_request(call):
    """What the function sends first after signing in."""
    sent = []

    def answer(request):
        if request.url.path.endswith("/access-tokens"):
            return httpx.Response(200, json={"accessToken": "token"})
        sent.append(request)
        return httpx.Response(200, json={})

    http = httpx.AsyncClient(transport=httpx.MockTransport(answer))
    client = AsyncPublicApiClient(
        ApiKeyAuthConfig(api_secret_key="secret"),
        AsyncPublicApiClientConfiguration(default_account_number="ACC1"),
        http_client=http,
    )
    problem = None
    try:
        await asyncio.wait_for(call(client), 5)
    except Exception as error:  # the empty answer is expected to fail
        problem = error
    finally:
        await client.close()
    if not sent:
        raise SystemExit(f"nothing was sent: {problem!r}")
    request = sent[0]
    body = json.loads(request.content) if request.content else None
    return {
        "method": request.method,
        "path": request.url.path,
        "query": sorted([k, v] for k, v in request.url.params.multi_items()),
        "body": hide_later(body),
    }


def hide_later(value):
    """Expiry times depend on today's date, so they are saved as a word."""
    if isinstance(value, dict):
        return {key: hide_later(item) for key, item in value.items()}
    if isinstance(value, list):
        return [hide_later(item) for item in value]
    return "<later>" if value == LATER.strftime("%Y-%m-%dT%H:%M:%SZ") else value


def sent_name(name, field):
    alias = field.serialization_alias or field.alias
    return alias or re.sub(r"_(.)", lambda match: match[1].upper(), name)


def read_name(name, field):
    alias = field.validation_alias or field.alias or name
    return alias if isinstance(alias, str) else alias.choices[-1]


def names_in(value):
    if isinstance(value, dict):
        for key, item in value.items():
            yield key
            yield from names_in(item)
    elif isinstance(value, list):
        for item in value:
            yield from names_in(item)


def check_all_request_fields_are_used(requests):
    used = set()
    for request in requests.values():
        used.update(key for key, _ in request["query"])
        used.update(names_in(request["body"]))
    for model in REQUEST_MODELS:
        for name, field in model.model_fields.items():
            if sent_name(name, field) not in used:
                raise SystemExit(f"no case sends {model.__name__}.{name}")


def check_all_words_are_known():
    """Every word Python knows, such as an order status, has a Rust name."""
    rust = "\n".join(p.read_text() for p in (ROOT / "src").rglob("*.rs"))
    known = set(re.findall(r'"([^"\n]+)"', rust))
    for name in sdk.__all__:
        words = getattr(sdk, name)
        if not (inspect.isclass(words) and issubclass(words, Enum)):
            continue
        if words is sdk.SubscriptionStatus:  # never sent or received
            continue
        for word in words:
            if word.name not in ("UNKNOWN", "SIMPLE") and word.value not in known:
                raise SystemExit(f"Rust doesn't know {name} {word.value!r}")


# Fields Python calls text, but which hold something more specific.
SPECIAL = {
    "asOf": "2026-12-18",
    "openDate": "2026-12-18",
    "closeDate": "2026-12-18",
    "expirationDate": "2026-12-18",
    "optionExpireDate": "2026-12-18",
    "expirations": ["2026-12-18"],
}


# Numbers that Python leaves as text.
NUMBERS = {
    "suggestedSellPrice",
    "suggestedBuyPrice",
    "minBuyIncrementAmount",
    "minBuyAmount",
    "bidMinSize",
    "bidMarkup",
    "askMinSize",
    "askMarkup",
    "ratioQuantity",
}


def sample(annotation, name, pick):
    origin, options = typing.get_origin(annotation), typing.get_args(annotation)
    if origin is typing.Annotated:
        return sample(options[0], name, pick)
    if origin is typing.Union:
        options = [option for option in options if option is not type(None)]
        models = [o for o in options if inspect.isclass(o) and issubclass(o, BaseModel)]
        return sample(models[pick % len(models)] if models else options[0], name, pick)
    if name in SPECIAL:
        return SPECIAL[name]
    if origin in (list, typing.List):
        return [sample(options[0], name, pick)]
    if origin in (dict, typing.Dict):
        return {"key": sample(options[1], name, pick)}
    if annotation is typing.Any:
        return "anything"
    if issubclass(annotation, BaseModel):
        return sample_model(annotation, pick)
    if issubclass(annotation, Enum):
        return next(m.value for m in annotation if m.name != "UNKNOWN")
    simple = {
        bool: True,
        int: 3,
        float: "1.25",
        D: "1.25",
        datetime: "2026-12-18T15:30:00Z",
        date: "2026-12-18",
        str: "1.25" if name in NUMBERS else f"some {name}",
    }
    return simple[annotation]


def sample_model(model, pick=0):
    """An answer with every field Python knows filled in."""
    return {
        read_name(name, field): sample(field.annotation, read_name(name, field), pick)
        for name, field in model.model_fields.items()
    }


def sample_answers():
    answers = {}
    for name, model in ANSWERS.items():
        variants = []
        for pick in range(2):
            variant = sample_model(model, pick)
            model.model_validate(variant)
            if variant not in variants:
                variants.append(variant)
        answers[name] = variants
    return answers


def places(value, at=()):
    items = value.items() if isinstance(value, dict) else enumerate(value) if isinstance(value, list) else ()
    for key, item in items:
        yield (*at, key)
        yield from places(item, (*at, key))


def python_refuses(model, answer, place, change):
    answer = copy.deepcopy(answer)
    holder = answer
    for key in place[:-1]:
        holder = holder[key]
    change(holder, place[-1])
    try:
        model.model_validate(answer)
    except ValueError:
        return True
    return False


def needed_fields(answers):
    """Which fields Python can't do without, for each sample answer."""
    changes = {"missing": dict.pop, "null": lambda holder, key: holder.__setitem__(key, None)}
    logging.disable()
    needed = {
        name: [
            {
                how: [
                    "/" + "/".join(map(str, place))
                    for place in places(answer)
                    if (how == "null" or isinstance(place[-1], str))
                    and python_refuses(ANSWERS[name], answer, place, change)
                ]
                for how, change in changes.items()
            }
            for answer in variants
        ]
        for name, variants in answers.items()
    }
    logging.disable(logging.NOTSET)
    return needed


def check_functions():
    listed = tomllib.loads((ROOT / "parity" / "functions.toml").read_text())
    rust = "\n".join(path.read_text() for path in (ROOT / "src").rglob("*.rs"))
    problems = []
    for cls in COMPARED_CLASSES:
        entries = listed.pop(cls.__name__, {})
        public = {name for name in vars(cls) if not name.startswith("_")}
        problems += [f"{cls.__name__}.{n} isn't listed" for n in public - entries.keys()]
        problems += [f"{cls.__name__}.{n} no longer exists" for n in entries.keys() - public]
        for name, match in entries.items():
            if isinstance(match, dict):
                if not match.get("left_out"):
                    problems.append(f"{cls.__name__}.{name} needs a reason")
                continue
            function = match.split("::")[-1]
            if not re.search(rf"pub (async )?fn {function}\b", rust):
                problems.append(f"{cls.__name__}.{name}: no Rust {match}")
    problems += [f"unknown class {name}" for name in listed]
    if problems:
        raise SystemExit("functions.toml:\n  " + "\n  ".join(sorted(problems)))


async def main():
    check_functions()
    check_all_words_are_known()
    requests = {name: await first_request(call) for name, call in CASES.items()}
    check_all_request_fields_are_used(requests)
    streams = {
        "one": build_stream_url("https://api.public.com", ["ACC1"], ["order", "trade"]),
        "two": build_stream_url("https://api.public.com", ["A1", "B2"], ["order"]),
        "all": build_stream_url("https://api.public.com", ["*"], ["trade"]),
    }
    answers = sample_answers()
    recordings = {
        "requests.json": requests,
        "answers.json": answers,
        "needed_fields.json": needed_fields(answers),
        "stream_addresses.json": streams,
    }
    FIXTURES.mkdir(parents=True, exist_ok=True)
    changed = False
    for name, content in recordings.items():
        path = FIXTURES / name
        text = json.dumps(content, indent=2, sort_keys=True) + "\n"
        if path.exists() and path.read_text() == text:
            continue
        changed = True
        print(f"changed: {name}")
        if "--check" not in sys.argv:
            path.write_text(text)
    print(f"{len(requests)} requests, {len(ANSWERS)} answers, every function listed")
    if changed and "--check" in sys.argv:
        raise SystemExit(1)


asyncio.run(main())
