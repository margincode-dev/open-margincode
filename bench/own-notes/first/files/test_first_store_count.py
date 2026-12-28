import pytest

from tallyho.store import JsonFileStore, MemoryStore, last_id


@pytest.fixture(params=["memory", "json"])
def store(request, tmp_path):
    return MemoryStore() if request.param == "memory" else JsonFileStore(tmp_path)


def test_1(store):
    store.put_many("orders", [{"id": f"o{i:04d}"} for i in range(250)])
    assert last_id(store, "orders") == "o0249"


def test_2(store):
    assert last_id(store, "orders") is None
