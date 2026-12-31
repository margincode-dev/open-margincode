"""Turn structured log entries into single text lines."""

import re
from dataclasses import dataclass

LEVELS = ("debug", "info", "warning", "error")
SECRET = re.compile(r"\b(password|token|api_key)=\S+")


@dataclass
class Entry:
    """One log event."""

    time: str
    level: str
    source: str
    message: str


def level_rank(level):
    """Position of a level in LEVELS; raises ValueError for unknown ones."""
    return LEVELS.index(level.lower())


def at_least(entries, level):
    """Keep the entries at `level` or more severe."""
    floor = level_rank(level)
    return [e for e in entries if level_rank(e.level) >= floor]


def format_entry(entry, max_length=None):
    """Format one entry as `TIME LEVEL source: message`.

    Line breaks inside the message become single spaces.
    """
    message = " ".join(entry.message.splitlines())
    message = SECRET.sub(r"\1=***", message)
    line = f"{entry.time} {entry.level.upper()} {entry.source}: {message}".rstrip()
    if max_length is not None and len(line) > max_length:
        line = line[:max_length - 3] + "..."
    return line


def format_all(entries, level="debug"):
    """Format every entry at `level` or above, one per line."""
    return "\n".join(format_entry(e) for e in at_least(entries, level))


def count_by_level(entries):
    """Map each level seen to how many entries have it."""
    counts = {}
    for entry in entries:
        key = entry.level.lower()
        counts[key] = counts.get(key, 0) + 1
    return counts


def sources(entries):
    """The distinct sources, sorted."""
    return sorted({e.source for e in entries})


def from_source(entries, source):
    """The entries written by `source`, in order."""
    return [e for e in entries if e.source == source]


def worst_level(entries):
    """The most severe level present, or None when there are no entries."""
    if not entries:
        return None
    return max((e.level.lower() for e in entries), key=level_rank)
