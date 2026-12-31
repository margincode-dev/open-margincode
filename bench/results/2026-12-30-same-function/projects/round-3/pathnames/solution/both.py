"""Tidy file names before files are copied to a shared drive."""

import os
import re
import unicodedata

MAX_STEM = 32


def split_name(name):
    """The stem and extension of a file name."""
    return os.path.splitext(name.strip())


def is_hidden(name):
    """Dot files are left alone."""
    return name.startswith(".")


def clean_name(name):
    """A lower-case, hyphenated version of `name`."""
    if is_hidden(name):
        return name
    stem, ext = split_name(name)
    stem = unicodedata.normalize("NFKD", stem.lower())
    stem = "".join(c for c in stem if not unicodedata.combining(c))
    stem = re.sub(r"[^a-z0-9]+", "-", stem).strip("-")[:MAX_STEM].rstrip("-")
    if not stem:
        stem = "untitled"
    return stem + ext.lower()


def number(name, count):
    """`name` with a counter before the extension."""
    stem, ext = os.path.splitext(name)
    return f"{stem}-{count}{ext}"


def changed(renames):
    """Only the entries whose name actually differs."""
    return {old: new for old, new in renames.items() if old != new}


def plan_renames(names):
    """Map each name to a cleaned name that no other file gets."""
    taken = set()
    renames = {}
    for name in sorted(names):
        new = clean_name(name)
        count = 2
        while new in taken:
            new = number(clean_name(name), count)
            count += 1
        taken.add(new)
        renames[name] = new
    return renames


def fits_drive(name):
    """Whether the stem is short enough for the drive's sync client."""
    return len(split_name(name)[0]) <= MAX_STEM
