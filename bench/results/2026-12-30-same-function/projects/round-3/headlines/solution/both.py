"""Choosing which headline to show for a news story."""

from dataclasses import dataclass

MAX_LENGTH = 90


@dataclass
class Headline:
    """A candidate headline and how it has done so far."""

    text: str
    views: int = 0
    clicks: int = 0


def click_rate(headline):
    """Share of views that led to a click."""
    if not headline.views:
        return 0.0
    return headline.clicks / headline.views


def words(text):
    """The words of a headline, lower case, without punctuation."""
    cleaned = "".join(c if c.isalnum() else " " for c in text.lower())
    return cleaned.split()


def choose_headline(candidates, banned=()):
    """The text of the headline to show, or None if there is none.

    Candidates are in the editor's order of preference, which also
    settles ties.
    """
    blocked = {w.lower() for w in banned}
    allowed = [c for c in candidates if not blocked & set(words(c.text))]
    if not allowed:
        return None
    tested = [c for c in allowed if c.views >= 100]
    if not tested:
        return allowed[0].text
    best = max(tested, key=click_rate)
    return best.text


def too_long(candidates):
    """Headlines that will be cut off on a phone."""
    return [c.text for c in candidates if len(c.text) > MAX_LENGTH]


def record_view(headline, clicked=False):
    """Count one view, and the click if there was one."""
    headline.views += 1
    if clicked:
        headline.clicks += 1


def front_page(stories):
    """Map each story to the headline it should carry."""
    page = {}
    for story, candidates in stories.items():
        chosen = choose_headline(candidates)
        if chosen is not None:
            page[story] = chosen
    return page
