"""Currency conversion for a travel money desk."""

from decimal import ROUND_DOWN, Decimal

MINOR_UNITS = {"GBP": 2, "EUR": 2, "USD": 2, "CHF": 2, "JPY": 0, "KWD": 3}


class UnknownRate(LookupError):
    """There is no rate for the pair asked for."""


def parse_amount(text):
    """Turn user input such as '1,250.50' into a Decimal."""
    return Decimal(text.replace(",", "").strip())


def quantum(currency):
    """The smallest amount of a currency that can be handed over."""
    return Decimal(1).scaleb(-MINOR_UNITS[currency])


def load_rates(rows):
    """Build a rate table from (source, target, rate) rows."""
    rates = {}
    for source, target, rate in rows:
        value = Decimal(rate)
        if value <= 0:
            raise ValueError(f"rate for {source}/{target} must be positive")
        rates[(source, target)] = value
    return rates


def convert(amount, source, target, rates, fee_percent=Decimal("0")):
    """Convert `amount` of `source` into `target`.

    Without a direct rate the amount goes through US dollars. `fee_percent`
    of the amount is kept as commission. The result is rounded down to the
    target's smallest unit.
    """
    if amount < 0:
        raise ValueError("amount must not be negative")
    for currency in (source, target):
        if currency not in MINOR_UNITS:
            raise ValueError(f"unsupported currency {currency}")
    if source == target:
        return amount.quantize(quantum(target), rounding=ROUND_DOWN)
    if (source, target) in rates:
        rate = rates[(source, target)]
    elif (source, "USD") in rates and ("USD", target) in rates:
        rate = rates[(source, "USD")] * rates[("USD", target)]
    else:
        raise UnknownRate(f"{source}/{target}")
    fee = amount * fee_percent / 100
    result = (amount - fee) * rate
    return result.quantize(quantum(target), rounding=ROUND_DOWN)


def quote(amount, source, target, rates):
    """A printable quote for the customer."""
    received = convert(amount, source, target, rates)
    return f"{amount} {source} -> {received} {target}"


def inverse_pairs(rates):
    """The pairs for which the table also holds the opposite direction."""
    return sorted(pair for pair in rates if (pair[1], pair[0]) in rates)


def supported():
    """The currency codes the desk handles, sorted."""
    return sorted(MINOR_UNITS)
