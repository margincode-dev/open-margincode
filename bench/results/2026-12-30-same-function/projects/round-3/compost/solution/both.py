"""Carbon and nitrogen bookkeeping for a community compost site."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Material:
    """Properties of one feedstock. Carbon and nitrogen are fractions of dry weight."""

    carbon: float
    nitrogen: float
    moisture: float


MATERIALS = {
    "straw": Material(0.45, 0.006, 0.12),
    "dry leaves": Material(0.47, 0.009, 0.20),
    "grass clippings": Material(0.42, 0.028, 0.75),
    "kitchen scraps": Material(0.40, 0.025, 0.70),
    "coffee grounds": Material(0.50, 0.024, 0.60),
    "wood chips": Material(0.50, 0.001, 0.30),
}


def batch_ratio(parts, extra=None, with_advice=False):
    """Carbon to nitrogen ratio of a batch, to one decimal.

    `parts` is a list of (material name, wet kilograms).
    """
    table = {**MATERIALS, **(extra or {})}
    carbon = 0.0
    nitrogen = 0.0
    for name, kg in parts:
        material = table[name]
        dry = kg * (1 - material.moisture)
        carbon += dry * material.carbon
        nitrogen += dry * material.nitrogen
    if nitrogen == 0:
        raise ValueError("batch has no nitrogen")
    ratio = round(carbon / nitrogen, 1)
    if not with_advice:
        return ratio
    if ratio < 25:
        return ratio, "add browns"
    if ratio > 35:
        return ratio, "add greens"
    return ratio, "balanced"


def total_weight(parts):
    """Wet weight of the whole batch in kilograms."""
    return sum(kg for _, kg in parts)


def moisture(parts):
    """Share of the batch that is water, between 0 and 1."""
    weight = total_weight(parts)
    if weight == 0:
        return 0.0
    water = sum(kg * MATERIALS[name].moisture for name, kg in parts)
    return water / weight


def fits_bay(parts, bay_kg=400):
    """True if the batch can go into one bay."""
    return total_weight(parts) <= bay_kg


def describe(parts):
    """Short label for the sign on the bay."""
    names = ", ".join(sorted({name for name, _ in parts}))
    return f"{total_weight(parts):.0f} kg: {names}"
