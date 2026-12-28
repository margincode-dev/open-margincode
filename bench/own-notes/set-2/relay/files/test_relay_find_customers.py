import pytest

from tallyho import Customer
from tallyho.repository import Repository
from tallyho.store import MemoryStore


@pytest.mark.parametrize("text, found", [("ALICE", ["c1"]), ("jose", ["c2", "c3"]), ("José", ["c2", "c3"]), ("bob", [])])
def test_a_search_ignores_case_and_accents(text, found):
    repo = Repository(MemoryStore())
    for cid, name in (("c1", "Alice Martin"), ("c2", "José Díaz"), ("c3", "Jose Smith")):
        repo.save_customer(Customer(cid, name, "a@example.com"))
    assert [c.id for c in repo.find_customers(text)] == found
