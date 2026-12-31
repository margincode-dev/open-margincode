"""Sorting a household's washing into machine loads. Weights are in grams."""

from dataclasses import dataclass, field


@dataclass
class Item:
    """One thing to wash."""

    name: str
    colour: str
    temp: int
    weight_g: int
    delicate: bool = False


@dataclass
class Load:
    """What goes into the drum together."""

    colour: str
    temp: int
    items: list = field(default_factory=list)

    @property
    def weight(self):
        return sum(item.weight_g for item in self.items)


def parse_item(line):
    """Read 'name, colour, temp, grams[, delicate]'."""
    parts = [part.strip() for part in line.split(",")]
    if len(parts) not in (4, 5):
        raise ValueError(f"bad item line: {line!r}")
    name, colour, temp, grams = parts[:4]
    delicate = len(parts) == 5 and parts[4] == "delicate"
    return Item(name, colour.lower(), int(temp), int(grams), delicate)


def sort_loads(items, capacity_g):
    """Group items by colour and temperature into loads for one drum."""
    groups = {}
    for item in items:
        key = (item.colour, item.temp, item.delicate)
        groups.setdefault(key, []).append(item)
    loads = []
    for (colour, temp, delicate), members in sorted(groups.items()):
        limit = capacity_g // 2 if delicate else capacity_g
        opened = []
        for item in members:
            for load in opened:
                if load.weight + item.weight_g <= limit:
                    break
            else:
                load = Load(colour, temp)
                opened.append(load)
            load.items.append(item)
        loads.extend(opened)
    return loads


def describe(load):
    """One line for the list on the fridge."""
    names = ", ".join(item.name for item in load.items)
    return f"{load.colour} at {load.temp}C ({load.weight} g): {names}"


def total_weight(loads):
    """Weight of everything that was sorted."""
    return sum(load.weight for load in loads)
