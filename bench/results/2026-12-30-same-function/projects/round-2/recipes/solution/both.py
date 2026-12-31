"""Scaling recipes and writing shopping lists for a home kitchen."""

from dataclasses import dataclass, field


@dataclass
class Ingredient:
    """One line of a recipe.

    `fixed` marks an amount that does not depend on how many are eating,
    such as the oil for greasing a tin.
    """

    name: str
    quantity: float
    unit: str
    fixed: bool = False


@dataclass
class Recipe:
    """A dish, the number it serves and what goes in it."""

    title: str
    servings: int
    ingredients: list = field(default_factory=list)


def parse_ingredient(line):
    """Read a line such as '200 g flour' into an Ingredient."""
    parts = line.split(maxsplit=2)
    if len(parts) != 3:
        raise ValueError(f"cannot read ingredient: {line!r}")
    quantity, unit, name = parts
    return Ingredient(name, float(quantity), unit)


LARGER_UNIT = {"g": ("kg", 1000), "ml": ("l", 1000), "tsp": ("tbsp", 3)}


def scale_recipe(recipe, servings):
    """Return a copy of `recipe` that serves `servings` people."""
    if servings <= 0:
        raise ValueError("servings must be positive")
    factor = servings / recipe.servings
    scaled = []
    for item in recipe.ingredients:
        if item.fixed:
            scaled.append(Ingredient(item.name, item.quantity, item.unit, True))
            continue
        quantity, unit = item.quantity * factor, item.unit
        if unit in LARGER_UNIT and quantity >= LARGER_UNIT[unit][1]:
            unit, size = LARGER_UNIT[unit]
            quantity /= size
        scaled.append(Ingredient(item.name, round(quantity, 2), unit, item.fixed))
    return Recipe(recipe.title, servings, scaled)


def format_quantity(quantity):
    """Write a number without a pointless '.0'."""
    return f"{quantity:g}"


def format_ingredient(item):
    """One ingredient as it is printed on a card."""
    return f"{format_quantity(item.quantity)} {item.unit} {item.name}"


def recipe_card(recipe):
    """The whole recipe as text."""
    lines = [f"{recipe.title} (serves {recipe.servings})"]
    lines += [f"- {format_ingredient(item)}" for item in recipe.ingredients]
    return "\n".join(lines)


def shopping_list(recipes):
    """Add up ingredients that share a name and a unit."""
    totals = {}
    for recipe in recipes:
        for item in recipe.ingredients:
            key = (item.name, item.unit)
            totals[key] = totals.get(key, 0) + item.quantity
    return [Ingredient(name, round(total, 2), unit)
            for (name, unit), total in sorted(totals.items())]
