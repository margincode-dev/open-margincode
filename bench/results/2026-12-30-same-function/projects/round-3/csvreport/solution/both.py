"""Turn a CSV export into a fixed-width report for printing."""

import csv
import io

SEPARATOR = " | "
MAX_WIDTH = 24


def read_rows(text):
    """Parse CSV text into (header, rows), converting plain numbers."""
    parsed = list(csv.reader(io.StringIO(text)))
    if not parsed:
        return [], []
    header, *body = parsed
    return header, [[convert(cell) for cell in row] for row in body]


def convert(cell):
    """An int or float if the cell is one, None if empty, else the text."""
    if cell == "":
        return None
    for kind in (int, float):
        try:
            return kind(cell)
        except ValueError:
            pass
    return cell


def column_widths(header, rows, limit=MAX_WIDTH):
    """Width of each column: the longest entry, but no more than `limit`."""
    widths = [len(name) for name in header]
    for row in rows:
        for index, value in enumerate(row[: len(widths)]):
            length = 0 if value is None else len(str(value))
            widths[index] = max(widths[index], length)
    return [min(width, limit) for width in widths]


def format_row(values, widths):
    """One line of the table, without trailing spaces."""
    cells = []
    for value, width in zip(values, widths):
        text = "" if value is None else str(value)
        if len(text) > width:
            if isinstance(value, (int, float)):
                text = "#" * width
            else:
                text = text[: width - 1] + "~"
        if isinstance(value, (int, float)) and not isinstance(value, bool):
            cells.append(text.rjust(width))
        else:
            cells.append(text.ljust(width))
    line = SEPARATOR.join(cells)
    return line.rstrip()


def rule(widths):
    """The line drawn under the header."""
    return "-+-".join("-" * width for width in widths)


def render(text, limit=MAX_WIDTH):
    """The complete report for one CSV export."""
    header, rows = read_rows(text)
    if not header:
        return ""
    widths = column_widths(header, rows, limit)
    lines = [format_row(header, widths), rule(widths)]
    lines.extend(format_row(row, widths) for row in rows)
    return "\n".join(lines)
