"""Turn glossary terms in Markdown text into links."""

import re


def slug(term):
    """The anchor used for a term on the glossary page."""
    return re.sub(r"[^a-z0-9]+", "-", term.lower()).strip("-")


def load_glossary(lines):
    """Read 'term: definition' lines into {lowercase term: anchor}."""
    glossary = {}
    for line in lines:
        term, separator, _ = line.partition(":")
        if separator and term.strip():
            glossary[term.strip().lower()] = slug(term)
    return glossary


def term_pattern(glossary):
    """A pattern matching any term as a whole word, longest first."""
    terms = sorted(glossary, key=len, reverse=True)
    choice = "|".join(re.escape(term) for term in terms)
    return re.compile(rf"\b(?:{choice})\b", re.IGNORECASE)


def link_terms(text, glossary):
    """Return `text` with glossary terms linked to their entries.

    The text keeps its own capitalisation.
    Inline code spans are left as they are; outside them, only the first
    occurrence of each term is linked.
    """
    if not glossary:
        return text
    pattern = term_pattern(glossary)
    linked = set()

    def link(match):
        word = match.group(0)
        if word.lower() in linked:
            return word
        linked.add(word.lower())
        anchor = glossary[word.lower()]
        return f"[{word}](#{anchor})"

    parts = re.split(r"(`[^`]*`)", text)
    parts[::2] = [pattern.sub(link, part) for part in parts[::2]]
    return "".join(parts)


def used_terms(text, glossary):
    """The terms that occur in the text, sorted."""
    if not glossary:
        return []
    return sorted({m.group(0).lower() for m in term_pattern(glossary).finditer(text)})


def unused_terms(pages, glossary):
    """Terms that no page mentions, sorted."""
    seen = set()
    for page in pages:
        seen.update(used_terms(page, glossary))
    return sorted(set(glossary) - seen)


def glossary_page(lines):
    """Render the glossary itself, in alphabetical order."""
    entries = []
    for line in lines:
        term, separator, definition = line.partition(":")
        if separator and term.strip():
            entries.append((term.strip(), definition.strip()))
    entries.sort(key=lambda entry: entry[0].lower())
    return "\n\n".join(f"## {term}\n\n{definition}" for term, definition in entries)
