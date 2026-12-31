"""Stocking advice for a fish shop. Fish lengths are in centimetres, tanks in litres."""

from dataclasses import dataclass, field

LITRES_PER_CM = 2


@dataclass
class Species:
    """A kind of fish on sale."""

    name: str
    sale_cm: int
    adult_cm: int
    min_group: int = 1


@dataclass
class Tank:
    """A customer's tank and the fish already in it, as (species, count)."""

    litres: int
    fish: list = field(default_factory=list)


def count_of(tank, species):
    """How many fish of a species are in the tank."""
    return sum(n for s, n in tank.fish if s.name == species.name)


def used_litres(tank):
    """Water already spoken for by the fish in the tank."""
    return sum(s.adult_cm * n * LITRES_PER_CM for s, n in tank.fish)


def max_addable(tank, species):
    """How many more fish of this species the tank can take.

    The fish already in the tank keep the room they need.
    """
    free = tank.litres - used_litres(tank)
    if free <= 0:
        return 0
    per_fish = species.adult_cm * LITRES_PER_CM
    count = free // per_fish
    if count_of(tank, species) + count < species.min_group:
        return 0
    return count


def can_add(tank, species, count):
    """Whether the shop may sell `count` of this species for the tank."""
    return 0 < count <= max_addable(tank, species)


def advice(tank, catalogue):
    """Names and numbers of the species that could go into the tank."""
    options = []
    for species in catalogue:
        number = max_addable(tank, species)
        if number:
            options.append(f"{species.name}: up to {number}")
    return options


def stock_summary(tank):
    """What is in the tank, one line per entry."""
    return [f"{n} x {s.name}" for s, n in tank.fish]
