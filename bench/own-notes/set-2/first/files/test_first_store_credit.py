from decimal import Decimal

import pytest

from tallyho import Customer, Money, Order, Product


@pytest.mark.parametrize("percent, cents", [("10", 450), ("1.33", 59), ("0.75", 33), ("0.02", 0)])
def test_1(percent, cents):
    o = Order("o1", Customer("c1", "Alice", "alice@example.com"))
    o.add(Product("MUG-1", "Blue mug", Money.of("22.50")), 2)
    assert o.loyalty_bonus(Decimal(percent)) == Money(cents)
