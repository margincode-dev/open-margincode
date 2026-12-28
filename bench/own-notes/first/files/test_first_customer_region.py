import pytest

from tallyho import Customer
from tallyho.errors import ValidationError


@pytest.mark.parametrize("name", ["555-0199", "Alice 42", "R2D2"])
def test_1(name):
    with pytest.raises(ValidationError) as e:
        Customer("c1", name, "alice@example.com")
    assert e.value.field == "name"
    assert name not in str(e.value)


def test_2():
    with pytest.raises(ValidationError):
        Customer("c1", "", "alice@example.com")
    assert Customer("c1", "Alice O'Neil", "alice@example.com").name == "Alice O'Neil"
