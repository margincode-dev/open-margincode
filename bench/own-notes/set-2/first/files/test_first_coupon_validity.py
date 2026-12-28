from datetime import date

from tallyho import Customer, Order


def test_1():
    alice = Customer("c1", "Alice", "alice@example.com")
    assert Order("o1", alice, placed_on=date(2026, 1, 2)).heading == "Order o1 of 2 Jan 2026"
    assert Order("o2", alice, placed_on=date(2026, 11, 30)).heading == "Order o2 of 30 Nov 2026"
    assert Order("o3", alice).heading == "Order o3"
