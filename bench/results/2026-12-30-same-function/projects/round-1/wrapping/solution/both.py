"""Greedy text wrapping for plain-text notices."""


def normalise(text):
    """Collapse all runs of whitespace to single spaces."""
    return " ".join(text.split())


def paragraphs(text):
    """Split text on blank lines, dropping empty paragraphs."""
    blocks, current = [], []
    for raw in text.splitlines():
        if raw.strip():
            current.append(raw)
        elif current:
            blocks.append(" ".join(current))
            current = []
    if current:
        blocks.append(" ".join(current))
    return blocks


def wrap(text, width, indent=""):
    """Wrap one paragraph into lines of at most `width` characters.

    A word longer than `width` gets a line of its own.
    """
    lines, current, prefix = [], "", ""
    for word in text.split():
        candidate = f"{current} {word}" if current else prefix + word
        if len(candidate) > width:
            if current:
                lines.append(current)
                prefix = indent
            while len(prefix + word) > width:
                room = width - len(prefix) - 1
                lines.append(prefix + word[:room] + "-")
                word = word[room:]
                prefix = indent
            current = prefix + word
        else:
            current = candidate
    if current:
        lines.append(current)
    return lines


def fill(text, width):
    """Wrap every paragraph, separating paragraphs with a blank line."""
    return "\n\n".join("\n".join(wrap(p, width)) for p in paragraphs(text))


def longest_line(lines):
    """Length of the longest line, or 0 when there are none."""
    return max((len(line) for line in lines), default=0)


def centre(line, width):
    """Pad a line on the left so that it sits in the middle."""
    gap = max(width - len(line), 0)
    return " " * (gap // 2) + line


def banner(title, width):
    """A centred title with a rule under it."""
    title = normalise(title)
    return centre(title, width) + "\n" + "=" * width
