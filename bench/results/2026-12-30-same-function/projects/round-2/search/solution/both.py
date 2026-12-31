"""Ranking for the search box of a small help centre."""

import re
from dataclasses import dataclass
from datetime import date


@dataclass(frozen=True)
class Article:
    """One help article."""

    title: str
    body: str
    updated: date


def words(text):
    """Lower-case words of a text."""
    return re.findall(r"[a-z0-9]+", text.lower())


def count_hits(terms, text):
    """How often any of the terms occurs in the text."""
    return sum(1 for word in words(text) if word in terms)


def has_phrase(phrase, text):
    """Whether the words of `phrase` occur in the text next to each other."""
    return f" {' '.join(phrase)} " in f" {' '.join(words(text))} "


def rank(articles, query, today=None):
    """Return the articles that match the query, best first.

    A match in the title is worth three points, one in the body a single
    point. Ties are settled by title.
    """
    terms = set(words(query))
    scored = []
    for article in articles:
        score = 3 * count_hits(terms, article.title)
        score += count_hits(terms, article.body)
        phrase = words(query)
        if len(phrase) > 1 and has_phrase(phrase, article.title):
            score += 5
        if score == 0:
            continue
        if today is not None and (today - article.updated).days <= 30:
            score += score * 50 // 100
        scored.append((score, article))
    scored.sort(key=lambda pair: (-pair[0], pair[1].title))
    return [article for _, article in scored]


def snippet(article, query, width=60):
    """A short piece of the body around the first matching word."""
    terms = set(words(query))
    for match in re.finditer(r"[A-Za-z0-9]+", article.body):
        if match.group().lower() in terms:
            start = max(match.start() - width // 2, 0)
            return article.body[start:start + width].strip()
    return article.body[:width].strip()


def recently_updated(articles, since):
    """Articles changed on or after `since`, newest first."""
    changed = [a for a in articles if a.updated >= since]
    return sorted(changed, key=lambda a: a.updated, reverse=True)


def results_page(articles, query, page=1, size=10):
    """One page of ranked results."""
    found = rank(articles, query)
    start = (page - 1) * size
    return found[start:start + size]
