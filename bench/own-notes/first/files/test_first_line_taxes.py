from datetime import date

from tallyho import Customer, Money, Order, Product
from tallyho.pricing import quote_order
from tallyho.pricing.coupons import Coupon, CouponBook


def _quote(prices, *coupons):
    o = Order("o1", Customer("c1", "Alice", "alice@example.com", "US-CA"))
    for i, price in enumerate(prices):
        o.add(Product(f"ITEM-{i}", f"Item {i}", Money.of(price), "misc"), 1)
    o.coupon_codes = [c.code for c in coupons]
    return quote_order(o, CouponBook(list(coupons)), today=date(2026, 1, 2))


def test_1():
    q = _quote(["3.33", "7.77"], Coupon("TEN", "percent", "10"))
    assert [sku for sku, _ in q.line_discounts] == ["ITEM-0", "ITEM-1"]


def test_2():
    for prices in (["0.33", "0.33", "0.33"], ["3.33", "7.77", "1.01", "9.99", "0.55"]):
        for coupon in (Coupon("TEN", "percent", "10"), Coupon("OFF", "fixed", "0.50")):
            q = _quote(prices, coupon)
            taken = q.subtotal.minor - q.discounted.minor
            assert sum(m.minor for _, m in q.line_discounts) == taken, (prices, coupon.code)
