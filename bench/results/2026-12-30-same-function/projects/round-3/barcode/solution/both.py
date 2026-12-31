"""Product codes for a shop's stock system."""

COUNTRY_PREFIXES = {
    "00": "USA and Canada",
    "40": "Germany",
    "50": "United Kingdom",
    "73": "Sweden",
    "93": "Australia",
}


def check_digit(body):
    """The GS1 check digit for a string of digits (without the check digit)."""
    total = 0
    for position, char in enumerate(reversed(body)):
        weight = 3 if position % 2 == 0 else 1
        total += int(char) * weight
    return (10 - total % 10) % 10


def is_valid(code):
    """Return True if `code` is a well formed EAN-13 or EAN-8."""
    code = code.replace(" ", "").replace("-", "")
    if len(code) not in (8, 13):
        return False
    if not code.isdigit():
        return False
    body = code[:-1]
    expected = check_digit(body)
    return expected == int(code[-1])


def complete(body):
    """Append the check digit to a 12 digit body."""
    if len(body) != 12 or not body.isdigit():
        raise ValueError("expected 12 digits")
    return body + str(check_digit(body))


def origin(code):
    """Name of the numbering organisation that issued an EAN-13, if known."""
    return COUNTRY_PREFIXES.get(code[:2], "unknown")


def is_in_store(code):
    """True for codes the shop prints itself (prefix 20 to 29)."""
    return len(code) == 13 and code.startswith("2")


def is_book(code):
    """True for an EAN-13 in the range used for ISBNs."""
    return len(code) == 13 and code.startswith(("978", "979"))


def rejected(codes):
    """The codes from a delivery list that fail the check, in order."""
    return [code for code in codes if not is_valid(code)]


def label(code, name):
    """Text printed under the bars on a shelf label."""
    if not is_valid(code):
        raise ValueError(f"bad product code: {code!r}")
    return f"{name}\n{code[0]} {code[1:7]} {code[7:]}"
