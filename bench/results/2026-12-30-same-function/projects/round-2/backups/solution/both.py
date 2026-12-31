"""Decide which backup files to keep and which to delete."""

import re
from dataclasses import dataclass
from datetime import datetime

NAME = re.compile(r"^(?P<label>[a-z0-9]+)-(?P<stamp>\d{8}T\d{4})\.tar\.gz$")


@dataclass(frozen=True)
class Backup:
    """One backup file, described by its name."""

    name: str
    label: str
    taken: datetime


def parse_name(name):
    """Return the Backup for a file name, or None when it is not one of ours."""
    match = NAME.match(name)
    if match is None:
        return None
    taken = datetime.strptime(match["stamp"], "%Y%m%dT%H%M")
    return Backup(name, match["label"], taken)


def group_by_label(backups):
    """Backups per label, newest first."""
    groups = {}
    for backup in backups:
        groups.setdefault(backup.label, []).append(backup)
    for items in groups.values():
        items.sort(key=lambda b: b.taken, reverse=True)
    return groups


def plan_rotation(names, keep_last, keep_months=0, pinned=()):
    """Return the names to delete, sorted.

    The newest `keep_last` backups of each label are kept, and the newest
    one of each of the latest `keep_months` months. Files that are not
    backups are left alone. Names in `pinned` are always kept and do not
    take the place of any other backup.
    """
    if keep_last < 1:
        raise ValueError("keep_last must be at least 1")
    backups = []
    for name in names:
        backup = parse_name(name)
        if backup is not None:
            backups.append(backup)
    doomed = []
    for items in group_by_label(backups).values():
        loose = [b for b in items if b.name not in pinned]
        kept = {b.name for b in loose[:keep_last]}
        monthly = {}
        for b in loose:
            monthly.setdefault((b.taken.year, b.taken.month), b.name)
        kept.update(list(monthly.values())[:keep_months])
        doomed.extend(b.name for b in loose if b.name not in kept)
    return sorted(doomed)


def describe(names, keep_last):
    """A short report of what a rotation would do."""
    doomed = plan_rotation(names, keep_last)
    lines = [f"delete {name}" for name in doomed]
    lines.append(f"{len(doomed)} of {len(names)} files to delete")
    return "\n".join(lines)
