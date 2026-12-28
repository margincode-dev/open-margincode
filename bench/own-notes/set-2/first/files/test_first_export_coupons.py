from datetime import date

from tallyho import Customer, Money, Order, Product
from tallyho.ledger import Ledger
from tallyho.pricing.coupons import Coupon, CouponBook
from tallyho.workflow import Workflow


def test_1():
    coupons = CouponBook([Coupon("SAVE5", "fixed", "5.00", expires=date(2026, 1, 31))])
    order = Order("o1", Customer("c1", "Alice", "alice@example.com", "US-OR"), coupon_codes=["SAVE5"])
    order.add(Product("MUG-1", "Blue mug", Money.of("12.50")), 2)
    wf = Workflow(Ledger(), coupons=coupons)
    wf.place(order, date(2026, 1, 15))
    assert wf.amount_due(order) == Money.of("20.00")


def test_2():
    coupons = CouponBook([Coupon("SAVE5", "fixed", "5.00", expires=date(2026, 1, 31))])
    order = Order("o1", Customer("c1", "Alice", "alice@example.com", "US-OR"), coupon_codes=["SAVE5"])
    order.add(Product("MUG-1", "Blue mug", Money.of("12.50")), 2)
    wf = Workflow(Ledger(), coupons=coupons)
    wf.place(order, date(2026, 2, 1))
    assert wf.amount_due(order) == Money.of("25.00")
