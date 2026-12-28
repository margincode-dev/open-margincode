import pytest

from tallyho import Money, Product
from tallyho.errors import ValidationError
from tallyho.models import OrderStatus


def test_set_quantity_replaces_a_line(order, mug):
    order.set_quantity(mug, 5)
    assert [(l.product.sku, l.quantity) for l in order.lines if l.product.sku == "MUG-1"] == [("MUG-1", 5)]
    assert order.item_count() == 6


def test_set_quantity_adds_a_product_the_order_lacks(order):
    pen = Product("PEN-2", "Red pen", Money.of("1.50"))
    order.set_quantity(pen, 3)
    assert [(l.product.sku, l.quantity) for l in order.lines if l.product.sku == "PEN-2"] == [("PEN-2", 3)]


def test_set_quantity_zero_removes_the_line(order, mug):
    order.set_quantity(mug, 0)
    assert all(l.product.sku != "MUG-1" for l in order.lines)
    pen = Product("PEN-2", "Red pen", Money.of("1.50"))
    order.set_quantity(pen, 0)
    assert all(l.product.sku != "PEN-2" for l in order.lines)


def test_only_draft_orders_change(order, mug):
    order.status = OrderStatus.PLACED
    with pytest.raises(ValidationError):
        order.set_quantity(mug, 1)
