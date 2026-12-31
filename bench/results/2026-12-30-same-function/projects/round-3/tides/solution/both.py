"""Tide predictions for a small harbour. Heights are centimetres above chart datum."""

from datetime import datetime, timedelta


def parse_reading(line):
    """Read a line such as '2025-03-04T06:00,215' into (time, height)."""
    stamp, height = line.strip().split(",")
    return datetime.fromisoformat(stamp), int(height)


def load_readings(lines):
    """Parse all non-blank, non-comment lines and sort them by time."""
    samples = [parse_reading(line) for line in lines
               if line.strip() and not line.startswith("#")]
    return sorted(samples)


def safe_windows(samples, needed, min_minutes=0, daylight=None):
    """Return (start, end) pairs during which the water is at least `needed` deep.

    `samples` are (time, height) pairs in time order. A window runs from its
    first deep-enough sample to its last one.
    With `daylight` as (sunrise, sunset), windows are cut to that span.
    Windows then shorter than `min_minutes` are left out.
    """
    windows = []
    start = end = None
    for when, height in samples:
        if height >= needed:
            start = start or when
            end = when
        elif start is not None:
            windows.append((start, end))
            start = None
    if start is not None:
        windows.append((start, end))
    if daylight:
        sunrise, sunset = daylight
        windows = [(max(start, sunrise), min(end, sunset)) for start, end in windows]
        windows = [(start, end) for start, end in windows if start <= end]
    return [(start, end) for start, end in windows
            if end - start >= timedelta(minutes=min_minutes)]


def high_water(samples):
    """The (time, height) of the highest sample."""
    return max(samples, key=lambda sample: sample[1])


def low_water(samples):
    """The (time, height) of the lowest sample."""
    return min(samples, key=lambda sample: sample[1])


def tidal_range(samples):
    """Difference between the highest and lowest heights."""
    return high_water(samples)[1] - low_water(samples)[1]


def daily(samples, day):
    """Only the samples that fall on the date `day`."""
    return [sample for sample in samples if sample[0].date() == day]


def format_window(window):
    """Render a window as '06:00-08:30'."""
    start, end = window
    return f"{start:%H:%M}-{end:%H:%M}"


def notice(samples, needed):
    """The line posted on the harbour office door."""
    windows = safe_windows(samples, needed)
    if not windows:
        return "No safe passage"
    return "Safe passage: " + ", ".join(format_window(w) for w in windows)
