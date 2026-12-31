"""Tag suggestions for a photo library."""

import re
from dataclasses import dataclass, field

HIGH_ISO = 1600


@dataclass
class Photo:
    """What we know about one picture."""

    filename: str
    caption: str = ""
    iso: int = 100


@dataclass
class Vocabulary:
    """The library's controlled list of tags and how they relate."""

    tags: set = field(default_factory=set)
    synonyms: dict = field(default_factory=dict)
    parents: dict = field(default_factory=dict)


def words(text):
    """Lower-case words of a caption, in order."""
    return re.findall(r"[a-z0-9]+", text.lower())


def suggest_tags(photo, vocabulary, limit=8):
    """Tags for a photo, in the order the caption mentions them."""
    found = []
    for word in words(photo.caption):
        word = vocabulary.synonyms.get(word, word)
        if word in vocabulary.tags:
            tag = word
            while tag:
                if tag not in found:
                    found.append(tag)
                tag = vocabulary.parents.get(tag)
    if photo.iso >= HIGH_ISO and "low-light" not in found:
        found.append("low-light")
    return found[:limit]


def tag_library(photos, vocabulary):
    """Suggested tags for every photo, by filename."""
    return {photo.filename: suggest_tags(photo, vocabulary) for photo in photos}


def tag_counts(tagged):
    """How often each tag was suggested."""
    counts = {}
    for tags in tagged.values():
        for tag in tags:
            counts[tag] = counts.get(tag, 0) + 1
    return counts


def search(tagged, tag):
    """Filenames carrying `tag`, sorted."""
    return sorted(name for name, tags in tagged.items() if tag in tags)


def untagged(tagged):
    """Filenames that still need a person to look at them."""
    return sorted(name for name, tags in tagged.items() if not tags)
