from datetime import date

from tallyho.ledger import Ledger
from tallyho.workflow import Workflow


def test_watch_sees_every_event_published_after_it(order):
    wf = Workflow(Ledger())
    wf.bus.publish("shop.opened", {"id": "s1"})
    seen = []
    wf.watch(lambda event, payload: seen.append((event, payload["id"])))
    wf.place(order, date(2026, 1, 1))
    wf.pay(order, date(2026, 1, 2))
    wf.bus.publish("stock.low", {"id": "MUG-1"})
    assert seen == [("order.placed", "o1"), ("order.paid", "o1"), ("stock.low", "MUG-1")]


def test_watch_keeps_the_events_own_handlers(order):
    wf = Workflow(Ledger())
    own, every = [], []
    wf.bus.subscribe("order.placed", lambda e, p: own.append(e))
    wf.watch(lambda e, p: every.append(e))
    wf.place(order, date(2026, 1, 1))
    assert own == ["order.placed"]
    assert every == ["order.placed"]
