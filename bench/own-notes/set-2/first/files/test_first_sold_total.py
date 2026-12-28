from tallyho import Customer, Money, Order, Product
from tallyho.repository import Repository
from tallyho.store import MemoryStore


def test_1():
    repo = Repository(MemoryStore())
    alice = Customer("c1", "Alice", "alice@example.com")
    repo.save_customer(alice)
    for sku, price in (("MUG-1", "12.50"), ("PEN-1", "1.00")):
        repo.save_product(Product(sku, "Thing", Money.of(price)))
    order = Order("o1", alice)
    order.add(repo.product("MUG-1"), 2)
    order.add(repo.product("PEN-1"), 3)
    repo.save_order(order)
    assert repo.order_subtotal("o1") == Money.of("28.00")
    repo.save_product(Product("MUG-1", "Thing", Money.of("15.00")))
    assert repo.order_subtotal("o1") == Money.of("28.00")
