import pytest

from tallyho import Customer, Order
from tallyho.errors import NotFound
from tallyho.repository import CUSTOMERS, ORDERS, Repository
from tallyho.store import JsonFileStore, MemoryStore


@pytest.fixture(params=["memory", "json"])
def repo(request, tmp_path, mug):
    r = Repository(MemoryStore() if request.param == "memory" else JsonFileStore(tmp_path))
    r.save_product(mug)
    for cid, name in [("c1", "Alice"), ("c2", "Bob")]:
        r.save_customer(Customer(cid, name, f"{name.lower()}@example.com"))
    for oid, cid in [("o000001", "c1"), ("o000002", "c2"), ("o000003", "c1")]:
        o = Order(oid, r.customer(cid))
        o.add(mug, 1)
        r.save_order(o)
    return r


def test_forget_removes_the_customer_and_their_orders(repo):
    repo.forget_customer("c1")
    with pytest.raises(NotFound):
        repo.store.get(CUSTOMERS, "c1")
    for oid in ("o000001", "o000003"):
        with pytest.raises(NotFound):
            repo.store.get(ORDERS, oid)
    assert repo.customer("c2").name == "Bob"
    assert [o.id for o in repo.orders()] == ["o000002"]


def test_forgetting_someone_never_stored_does_nothing(repo):
    repo.forget_customer("c404")
    assert [o.id for o in repo.orders()] == ["o000001", "o000002", "o000003"]
    repo.forget_customer("c1")
    repo.forget_customer("c1")
