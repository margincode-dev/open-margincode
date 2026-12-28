from tallyho.money import Money
from tallyho.report.table import render_receipt


def test_each_line_is_exactly_the_width():
    out = render_receipt([("Blue mug", Money.of("12.50")), ("Pen", Money.of("1.20"))])
    lines = out.split("\n")
    assert len(lines) == 2
    assert all(len(line) == 32 for line in lines), lines
    assert lines[0].startswith("Blue mug ") and lines[0].endswith(" 12.50 USD")
    assert lines[1].startswith("Pen ") and lines[1].endswith(" 1.20 USD")


def test_a_long_name_is_shortened_to_fit():
    name = "Extra large blue mug with a lid and a saucer"
    for width in (32, 24):
        line = render_receipt([(name, Money.of("12.50"))], width)
        assert len(line) == width, (width, line)
        assert line.endswith(" 12.50 USD")
        left = line[: -len(" 12.50 USD")].rstrip()
        assert left.endswith("…"), line
        assert name.startswith(left[:-1]) and len(left) > 5, line
