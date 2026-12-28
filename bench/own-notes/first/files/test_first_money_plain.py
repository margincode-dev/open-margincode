from tallyho import Money


def test_1():
    assert Money.of("12.34").format_accounting() == "12.34"
    assert Money.of("1200", "JPY").format_accounting() == "1200"
    assert Money.of("1.234", "KWD").format_accounting() == "1.234"


def test_2():
    assert Money.of("-12.34").format_accounting() == "(12.34)"
    assert Money(-1200, "JPY").format_accounting() == "(1200)"
