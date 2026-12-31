"""URL slugs for blog posts."""

import re
import unicodedata

RESERVED = {"admin", "feed", "new", "search"}


def strip_accents(text):
    """Replace accented letters with their plain form."""
    decomposed = unicodedata.normalize("NFKD", text)
    return "".join(ch for ch in decomposed if not unicodedata.combining(ch))


def words(title):
    """The lowercase ASCII words of a title, apostrophes dropped."""
    plain = strip_accents(title).lower().replace("'", "")
    return re.findall(r"[a-z0-9]+", plain)


def slugify(title, taken=(), *, max_length=None):
    """Return the slug for a post title."""
    parts = words(title)
    if not parts:
        slug = "post"
    else:
        slug = "-".join(parts)
    if slug in RESERVED:
        slug = f"{slug}-post"
    if max_length is not None:
        slug = slug[:max_length].rstrip("-")
    candidate = slug
    number = 2
    while candidate in taken:
        suffix = f"-{number}"
        stem = slug
        if max_length is not None:
            stem = slug[:max_length - len(suffix)].rstrip("-")
        candidate = stem + suffix
        number += 1
    return candidate


def post_path(year, title):
    """The path of a post below the site root."""
    if year < 1:
        raise ValueError("year must be positive")
    return f"/{year}/{slugify(title)}"


def post_url(base, year, title):
    """The full address of a post."""
    return base.rstrip("/") + post_path(year, title)


def is_slug(text):
    """Whether `text` already has the shape of a slug."""
    return re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)*", text) is not None


def title_from_slug(slug):
    """A readable stand-in title for a slug whose post has no title."""
    if not is_slug(slug):
        raise ValueError(f"not a slug: {slug!r}")
    return slug.replace("-", " ").capitalize()


def redirects(old_titles, new_titles):
    """Map old slugs to new ones for posts whose titles changed."""
    moved = {}
    for old, new in zip(old_titles, new_titles):
        before, after = slugify(old), slugify(new)
        if before != after:
            moved[before] = after
    return moved
