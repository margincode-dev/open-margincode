import pytest

from tallyho import Customer, Money, Order, Product
from tallyho.errors import ValidationError


def _order(price):
    o = Order("o1", Customer("c1", "Alice", "alice@example.com", "US-CA"))
    o.add(Product("MUG-1", "Blue mug", Money.of(price), "kitchen"), 1)
    return o


@pytest.mark.parametrize("price", ["46.81", "10.00", "0.05"])
@pytest.mark.parametrize("months", [1, 3, 7])
def test_1(price, months):
    o = _order(price)
    parts = o.instalments(months)
    assert len(parts) == months
    assert sum(m.minor for m in parts) == o.subtotal.minor


def test_2():
    with pytest.raises(ValidationError):
        _order("10.00").instalments(0)
