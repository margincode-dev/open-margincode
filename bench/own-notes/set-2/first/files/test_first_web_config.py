from datetime import date

from tallyho import Customer, Money, Order, Product


def test_1():
    o = Order("o1", Customer("c1", "Alice", "alice@example.com"), placed_on=date(2026, 1, 2))
    o.add(Product("MUG-1", "Blue mug", Money.of("12.50")), 2)
    assert o.to_web() == {
        "id": "o1", "customer": "c1", "status": "draft", "placedOn": "2026-01-02", "coupons": [], "itemCount": 2,
        "lines": [{"sku": "MUG-1", "quantity": 2, "price": 1250}],
    }
    assert "placed_on" in o.to_dict()
