"""Clean contact lists exported from spreadsheets before import."""

import csv
import io

COLUMNS = ("name", "email", "city")


def read_csv(text):
    """Parse CSV text into dicts keyed by lower-case header names."""
    reader = csv.DictReader(io.StringIO(text))
    return [
        {(key or "").strip().lower(): value or "" for key, value in row.items()}
        for row in reader
    ]


def tidy(value):
    """Trim a value and collapse runs of spaces."""
    return " ".join(value.split())


def clean_rows(rows):
    """Return the rows ready to import, in their original order.

    Values are tidied and addresses lower-cased. Rows without a usable
    address are left out.
    """
    cleaned = []
    seen = set()
    for row in rows:
        record = {column: tidy(row.get(column, "")) for column in COLUMNS}
        record["email"] = record["email"].lower()
        if "@" not in record["email"]:
            continue
        if not record["name"]:
            continue
        if record["email"] in seen:
            continue
        seen.add(record["email"])
        cleaned.append(record)
    return cleaned


def write_csv(records):
    """Render cleaned records as CSV text."""
    out = io.StringIO()
    writer = csv.DictWriter(out, fieldnames=COLUMNS, lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
    return out.getvalue()


def count_by_city(records):
    """How many records each city has; blank cities are grouped as 'unknown'."""
    counts = {}
    for record in records:
        city = record["city"] or "unknown"
        counts[city] = counts.get(city, 0) + 1
    return counts


def missing_columns(rows):
    """Expected columns that no row has."""
    present = {key for row in rows for key in row}
    return [column for column in COLUMNS if column not in present]


def import_text(text):
    """Clean a whole CSV document."""
    return write_csv(clean_rows(read_csv(text)))
