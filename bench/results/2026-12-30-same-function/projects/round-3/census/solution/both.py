"""Age-band tables from a parish population register."""

from dataclasses import dataclass
from datetime import date
from typing import Optional

BANDS = (("0-15", 0, 15), ("16-64", 16, 64), ("65+", 65, 200))


@dataclass
class Person:
    """One entry in the register."""

    name: str
    born: Optional[date]
    ward: str
    left: Optional[date] = None


def age_on(born, day):
    """Completed years of age on `day`."""
    had_birthday = (day.month, day.day) >= (born.month, born.day)
    return day.year - born.year - (0 if had_birthday else 1)


def parse_date(text):
    """A date from 'YYYY-MM-DD', or None when the field is blank."""
    text = text.strip()
    return date.fromisoformat(text) if text else None


def load_person(row):
    """A Person from a row of the register export."""
    return Person(row["name"].strip(), parse_date(row.get("born", "")),
                  row["ward"].strip(), parse_date(row.get("left", "")))


def age_band_counts(people, reference):
    """How many people fall in each age band on `reference`."""
    counts = {label: 0 for label, _, _ in BANDS}
    counts["unknown"] = 0
    for person in people:
        if person.left is not None and person.left <= reference:
            continue
        if person.born is None:
            counts["unknown"] += 1
            continue
        if person.born > reference:
            continue
        age = age_on(person.born, reference)
        for label, low, high in BANDS:
            if low <= age <= high:
                counts[label] += 1
                break
    return counts


def in_ward(people, ward):
    """The entries for one ward."""
    return [person for person in people if person.ward == ward]


def wards(people):
    """Every ward named in the register, in order."""
    return sorted({person.ward for person in people})


def table(counts):
    """The counts as lines of a plain-text table."""
    return [f"{label:8}{value:>6}" for label, value in counts.items()]
