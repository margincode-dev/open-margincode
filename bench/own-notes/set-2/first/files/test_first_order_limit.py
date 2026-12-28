import pytest

from tallyho import Money, Product
from tallyho.errors import CurrencyMismatch


def test_1():
    mug, pen = Product("MUG-1", "Blue mug", Money.of("12.50")), Product("PEN-1", "Pen", Money.of("1.00"))
    assert pen.cheaper_than(mug) and not mug.cheaper_than(pen) and not mug.cheaper_than(mug)


def test_2():
    mug, tea = Product("MUG-1", "Blue mug", Money.of("12.50")), Product("TEA-1", "Tea", Money.of("900", "JPY"))
    with pytest.raises(CurrencyMismatch):
        tea.cheaper_than(mug)
