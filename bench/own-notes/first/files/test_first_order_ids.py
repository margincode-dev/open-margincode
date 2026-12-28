from tallyho import Customer
from tallyho.repository import Repository
from tallyho.store import MemoryStore


def test_1():
    repo = Repository(MemoryStore())
    assert repo.next_customer_id() == "c000001"
    for name in ("Alice", "Bob"):
        repo.save_customer(Customer(repo.next_customer_id(), name, "a@example.com"))
    assert repo.next_customer_id() == "c000003"
