from datetime import date

from tallyho import Customer, Money, Order, Product
from tallyho.repository import Repository
from tallyho.store import MemoryStore


def test_a_removed_customer_is_archived_and_their_orders_still_load():
    repo = Repository(MemoryStore())
    alice = Customer("c1", "Alice", "alice@example.com")
    mug = Product("MUG-1", "Blue mug", Money.of("12.50"))
    order = Order("o1", alice)
    order.add(mug, 2)
    repo.save_customer(alice)
    repo.save_product(mug)
    repo.save_order(order)
    repo.remove_customer("c1", date(2026, 1, 2))
    record = repo.store.get("customers", "c1")
    assert record["archived_on"] == "2026-01-02"
    assert record["name"] == "Alice"
    assert repo.order("o1").customer.name == "Alice"
