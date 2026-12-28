import pytest

from tallyho import Money, Product
from tallyho.repository import Repository
from tallyho.store import MemoryStore


@pytest.mark.parametrize("text, found", [("MUG", ["A1", "A2"]), ("cafe", ["A1", "A3"]), ("CAFÉ", ["A1", "A3"]), ("tea", [])])
def test_1(text, found):
    repo = Repository(MemoryStore())
    for sku, name in (("A1", "Café mug"), ("A2", "Blue Mug"), ("A3", "Cafe table")):
        repo.save_product(Product(sku, name, Money.of("5")))
    assert [p.sku for p in repo.find_products(text)] == found
