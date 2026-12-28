from tallyho.pricing.coupons import Coupon, CouponBook


def test_1():
    book = CouponBook([Coupon("SAVE10", "percent", "10")])
    book.rename(" save10 ", " spring10 ")
    assert book.get("SAVE10") is None
    assert book.get("SPRING10") is not None
    assert book.get("spring10").value == "10"


def test_2():
    book = CouponBook([Coupon("SAVE10", "percent", "10")])
    book.rename("NOPE", "OTHER")
    assert book.get("OTHER") is None
    assert book.get("save10") is not None
