from datetime import date

from tallyho import Customer, Money, Order, Product
from tallyho.repository import Repository
from tallyho.store import MemoryStore


def test_1():
    repo = Repository(MemoryStore())
    alice = Customer("c1", "Alice", "alice@example.com")
    mug = Product("MUG-1", "Blue mug", Money.of("12.50"))
    order = Order("o1", alice)
    order.add(mug, 2)
    repo.save_customer(alice)
    repo.save_product(mug)
    repo.save_product(Product("PEN-1", "Pen", Money.of("1")))
    repo.save_order(order)
    repo.remove_product("MUG-1", date(2026, 1, 2))
    assert repo.store.get("products", "MUG-1")["archived_on"] == "2026-01-02"
    assert [p.sku for p in repo.products()] == ["PEN-1"]
    assert repo.order("o1").item_count() == 2
