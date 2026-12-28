from tallyho import Customer, Money, Order, Product
from tallyho.repository import Repository
from tallyho.store import MemoryStore


def sell(repo, oid, quantity):
    order = Order(oid, repo.customer("c1"))
    order.add(repo.product("MUG-1"), quantity)
    order.add(repo.product("PEN-1"), 1)
    repo.save_order(order)


def test_sold_counts_each_sale_at_its_own_price():
    repo = Repository(MemoryStore())
    repo.save_customer(Customer("c1", "Alice", "alice@example.com"))
    repo.save_product(Product("MUG-1", "Blue mug", Money.of("12.50")))
    repo.save_product(Product("PEN-1", "Pen", Money.of("1.00")))
    sell(repo, "o1", 2)
    assert repo.sold("MUG-1") == Money.of("25.00")
    repo.save_product(Product("MUG-1", "Blue mug", Money.of("15.00")))
    sell(repo, "o2", 1)
    assert repo.sold("MUG-1") == Money.of("40.00")
    assert repo.sold("PEN-1") == Money.of("2.00")
