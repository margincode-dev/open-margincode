"""Shipping labels for a small online shop."""

import textwrap
from dataclasses import dataclass

HOME_COUNTRY = "NL"
LABEL_WIDTH = 30


@dataclass
class Parcel:
    """One parcel waiting to be sent."""

    name: str
    street: str
    postcode: str
    city: str
    country: str
    grams: int
    contents: str = ""
    value_cents: int = 0


def format_weight(grams):
    """Weight in kilograms with one decimal, rounded up."""
    tenths = -(-grams // 100)
    return f"{tenths // 10}.{tenths % 10} kg"


def format_value(cents):
    """A declared value in euros."""
    return f"EUR {cents // 100}.{cents % 100:02d}"


def label_lines(parcel):
    """The lines printed on a parcel's label, top to bottom."""
    if not parcel.name.strip() or not parcel.street.strip():
        raise ValueError("a label needs a name and a street")
    lines = [
        parcel.name.strip(),
        parcel.street.strip(),
        f"{parcel.postcode.strip().upper()} {parcel.city.strip().upper()}",
    ]
    if parcel.country.upper() != HOME_COUNTRY:
        lines.append(parcel.country.upper())
        lines.append(
            f"CUSTOMS: {parcel.contents.strip()}, {format_value(parcel.value_cents)}"
        )
    wrapped = [part for line in lines for part in textwrap.wrap(line, LABEL_WIDTH)]
    wrapped.append(format_weight(parcel.grams))
    return wrapped


def render(parcel):
    """The label as one block of text."""
    return "\n".join(label_lines(parcel))


def postage_band(parcel):
    """The price band by weight."""
    if parcel.grams <= 2000:
        return "small"
    if parcel.grams <= 10000:
        return "medium"
    return "large"


def batch(parcels):
    """All labels, separated by blank lines, in postcode order."""
    ordered = sorted(parcels, key=lambda p: (p.country, p.postcode))
    return "\n\n".join(render(p) for p in ordered)
