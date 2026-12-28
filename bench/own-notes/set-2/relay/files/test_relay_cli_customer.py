from tallyho import Customer, Money, Product
from tallyho.cli import main
from tallyho.repository import Repository
from tallyho.store import JsonFileStore


def code(argv):
    try:
        return main(argv)
    except SystemExit as e:
        return e.code


def test_an_unknown_customer_exits_with_4(tmp_path, capsys):
    repo = Repository(JsonFileStore(tmp_path / "data"))
    repo.save_product(Product("MUG-1", "Blue mug", Money.of("12.50")))
    repo.save_customer(Customer("c1", "Alice", "alice@example.com"))
    config = tmp_path / "shop.ini"
    config.write_text(f"[shop]\nstore_dir = {tmp_path / 'data'}\n")
    assert code(["--config", str(config), "customer", "c1"]) == 0
    line = capsys.readouterr().out
    assert all(part in line for part in ("c1", "Alice", "alice@example.com"))
    assert code(["--config", str(config), "customer", "c9"]) == 4
    out, err = capsys.readouterr()
    assert out == "" and err.strip()
