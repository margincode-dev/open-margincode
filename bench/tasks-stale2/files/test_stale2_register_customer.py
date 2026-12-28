import pytest

from tallyho.errors import NotFound, ValidationError
from tallyho.repository import Repository
from tallyho.store import MemoryStore


def test_register_saves_and_returns_the_customer():
    repo = Repository(MemoryStore())
    c = repo.register("c7", "Ada", "ada@example.com", "GB")
    assert (c.id, c.name, c.email, c.region) == ("c7", "Ada", "ada@example.com", "GB")
    assert repo.customer("c7") == c
    assert repo.register("c8", "Bo", "bo@example.com").region == "US-CA"


@pytest.mark.parametrize("email", ["ada.example.com", "ada@example", "ada @example.com", ""])
def test_an_invalid_email_is_refused_and_nothing_is_saved(email):
    repo = Repository(MemoryStore())
    with pytest.raises(ValidationError):
        repo.register("c7", "Ada", email)
    with pytest.raises(NotFound):
        repo.customer("c7")
