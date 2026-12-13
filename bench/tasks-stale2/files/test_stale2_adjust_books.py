from datetime import date

import pytest

from tallyho.errors import ValidationError
from tallyho.ledger import Ledger
from tallyho.money import Money
from tallyho.workflow import Workflow

Z = Money.zero()


def test_an_adjustment_is_posted_and_published():
    wf = Workflow(Ledger())
    wf.adjust(date(2026, 2, 1), "till count", [("cash", Money(250), Z), ("revenue", Z, Money(250))])
    assert [(e.account, e.debit.minor, e.credit.minor, e.memo) for e in wf.ledger.entries] == [
        ("cash", 250, 0, "adjustment: till count"),
        ("revenue", 0, 250, "adjustment: till count"),
    ]
    assert wf.bus.history == [("ledger.adjusted", {"memo": "till count"})]
    assert wf.ledger.trial_balance_ok()


def test_an_adjustment_that_does_not_balance_is_refused():
    wf = Workflow(Ledger())
    with pytest.raises(ValidationError):
        wf.adjust(date(2026, 2, 1), "typo", [("cash", Money(250), Z), ("revenue", Z, Money(205))])
    assert wf.ledger.entries == []
    assert wf.bus.history == []
