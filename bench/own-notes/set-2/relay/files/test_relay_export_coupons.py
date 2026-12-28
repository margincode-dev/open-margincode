from datetime import date

from tallyho import Customer, Money, Order, Product
from tallyho.pricing.coupons import Coupon, CouponBook
from tallyho.report import orders_to_csv


def placed(oid, on):
    order = Order(oid, Customer("c1", "Alice", "alice@example.com", "US-OR"), placed_on=on, coupon_codes=["SAVE5"])
    order.add(Product("MUG-1", "Blue mug", Money.of("12.50")), 2)
    return order


def totals(text):
    return [line.split(",")[5] for line in text.splitlines()[1:]]


def test_a_coupon_counts_if_it_was_valid_when_the_order_was_placed():
    coupons = CouponBook([Coupon("SAVE5", "fixed", "5.00", expires=date(2026, 1, 31))])
    orders = [placed("o1", date(2026, 1, 15)), placed("o2", date(2026, 2, 1))]
    assert totals(orders_to_csv(orders, coupons)) == ["20.00", "25.00"]
    assert totals(orders_to_csv(orders)) == ["25.00", "25.00"]
