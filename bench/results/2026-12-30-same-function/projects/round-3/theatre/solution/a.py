"""Seat picking for a small theatre's box office."""

from dataclasses import dataclass

FREE = "."
TAKEN = "x"


@dataclass
class House:
    """Rows from front to back, and which of them can be reached without stairs."""

    rows: list
    step_free: frozenset = frozenset()


def free_blocks(row, size):
    """Indexes where `size` adjacent free seats begin."""
    return [start for start in range(len(row) - size + 1)
            if row[start:start + size] == FREE * size]


def off_centre(row, start, size):
    """How far the middle of a block is from the middle of the row."""
    return abs(2 * start + size - len(row))


def best_seats(house, party, step_free=False):
    """Pick `party` adjacent free seats as (row, first seat number), or None.

    Rows are tried from the front; in a row the block nearest the middle wins.
    """
    if party < 1:
        raise ValueError("party must be at least 1")
    for name, row in house.rows:
        if step_free and name not in house.step_free:
            continue
        starts = free_blocks(row, party)
        if not starts:
            continue
        best = min(starts, key=lambda s: (off_centre(row, s, party), s))
        return name, best + 1
    return None


def book(house, name, first, party):
    """Mark seats as sold, numbering seats from 1."""
    for index, (row_name, row) in enumerate(house.rows):
        if row_name != name:
            continue
        start = first - 1
        if start < 0 or row[start:start + party] != FREE * party:
            raise ValueError("seats are not free")
        house.rows[index] = (row_name, row[:start] + TAKEN * party + row[start + party:])
        return
    raise KeyError(name)


def seats_left(house):
    """Number of unsold seats in the house."""
    return sum(row.count(FREE) for _, row in house.rows)


def plan_view(house):
    """A printable picture of the house."""
    return "\n".join(f"{name:>2} {row}" for name, row in house.rows)
