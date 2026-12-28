import pytest

from tallyho import Customer, Money, Order, Product
from tallyho.errors import CurrencyMismatch


def test_a_limit_in_another_currency_is_refused():
    o = Order("o1", Customer("c1", "Alice", "alice@example.com"))
    o.add(Product("MUG-1", "Blue mug", Money.of("12.50")), 2)
    assert o.exceeds(Money.of("24.99")) and not o.exceeds(Money.of("25.00"))
    with pytest.raises(CurrencyMismatch):
        o.exceeds(Money.of("20.00", "EUR"))
