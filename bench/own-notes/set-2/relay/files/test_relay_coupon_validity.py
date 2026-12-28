from datetime import date

from tallyho.pricing.coupons import Coupon


def test_the_day_is_written_as_customers_read_it():
    assert Coupon("SAVE5", "fixed", "5", expires=date(2026, 3, 5)).validity == "valid until 5 Mar 2026"
    assert Coupon("SAVE5", "fixed", "5", expires=date(2026, 12, 31)).validity == "valid until 31 Dec 2026"
    assert Coupon("SAVE5", "fixed", "5").validity == ""
