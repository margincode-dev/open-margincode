"""Delivery rounds for a bicycle courier depot."""

from dataclasses import dataclass


@dataclass
class Parcel:
    """One parcel waiting at the depot."""

    ref: str
    street: str
    number: int
    weight: float
    express: bool = False


def street_order(parcel):
    """Sort key that walks streets in turn, by house number."""
    return (parcel.street.lower(), parcel.number)


def plan_rounds(parcels, capacity):
    """Split parcels into rounds no heavier than `capacity` kg.

    Parcels are loaded in street order; a new round starts when one will not fit.
    """
    too_heavy = [p.ref for p in parcels if p.weight > capacity]
    if too_heavy:
        raise ValueError(f"too heavy for the bike: {', '.join(too_heavy)}")
    ordered = sorted(parcels, key=lambda p: (not p.express, street_order(p)))
    rounds, load = [], 0
    for parcel in ordered:
        if not rounds or load + parcel.weight > capacity:
            rounds.append([])
            load = 0
        rounds[-1].append(parcel.ref)
        load += parcel.weight
    return rounds


def total_weight(parcels):
    """Combined weight in kg."""
    return sum(p.weight for p in parcels)


def heaviest(parcels):
    """The heaviest parcel, or None when there are none."""
    return max(parcels, key=lambda p: p.weight, default=None)


def manifest(parcels, capacity):
    """A printable sheet, one line per round."""
    by_ref = {p.ref: p for p in parcels}
    lines = []
    for number, refs in enumerate(plan_rounds(parcels, capacity), start=1):
        marks = [f"{ref}!" if by_ref[ref].express else ref for ref in refs]
        weight = total_weight([by_ref[ref] for ref in refs])
        lines.append(f"Round {number} ({weight:g} kg): {' '.join(marks)}")
    return "\n".join(lines)


def streets_covered(parcels):
    """The distinct streets, alphabetically."""
    return sorted({p.street for p in parcels}, key=str.lower)
