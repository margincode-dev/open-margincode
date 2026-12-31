"""Line breaking and timing for subtitle files."""

from dataclasses import dataclass

WEAK_WORDS = frozenset({"a", "an", "and", "at", "in", "of", "on", "or", "the", "to"})
READING_SPEED = 17


@dataclass
class Cue:
    """Text shown between two times, in milliseconds."""

    start: int
    end: int
    text: str


def split_line(text, width):
    """Break `text` at spaces into lines of at most `width` characters."""
    if width < 2:
        raise ValueError("width must be at least 2")
    lines = []
    current = ""
    for word in text.split():
        candidate = f"{current} {word}" if current else word
        if len(candidate) <= width:
            current = candidate
        else:
            head, _, last = current.rpartition(" ")
            if head and last.lower() in WEAK_WORDS and len(f"{last} {word}") <= width:
                lines.append(head)
                current = f"{last} {word}"
            else:
                if current:
                    lines.append(current)
                while len(word) > width:
                    lines.append(word[:width - 1] + "-")
                    word = word[width - 1:]
                current = word
    if current:
        lines.append(current)
    return lines


def timestamp(ms):
    """Format milliseconds the way SubRip files do."""
    seconds, millis = divmod(ms, 1000)
    minutes, seconds = divmod(seconds, 60)
    hours, minutes = divmod(minutes, 60)
    return f"{hours:02d}:{minutes:02d}:{seconds:02d},{millis:03d}"


def too_fast(cue):
    """Whether a viewer would struggle to read the cue in time."""
    duration = (cue.end - cue.start) / 1000
    return duration <= 0 or len(cue.text) / duration > READING_SPEED


def shift(cue, ms):
    """The cue moved by `ms` milliseconds, never starting before zero."""
    start = max(cue.start + ms, 0)
    return Cue(start, start + cue.end - cue.start, cue.text)


def render(cues, width=42):
    """The cues as the text of a SubRip file."""
    blocks = []
    for number, cue in enumerate(cues, start=1):
        times = f"{timestamp(cue.start)} --> {timestamp(cue.end)}"
        blocks.append("\n".join([str(number), times, *split_line(cue.text, width)]))
    return "\n\n".join(blocks) + "\n" if blocks else ""
