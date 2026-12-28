from decimal import Decimal

import pytest

from tallyho import Money
from tallyho.pricing import Quote


@pytest.mark.parametrize("percent, cents", [("10", 468), ("1", 46), ("2.5", 117), ("5.1", 238)])
def test_store_credit_is_rounded_down(percent, cents):
    q = Quote(Money(4500), [], Money(4500), Money(181), Money(4681))
    assert q.store_credit(Decimal(percent)) == Money(cents)
