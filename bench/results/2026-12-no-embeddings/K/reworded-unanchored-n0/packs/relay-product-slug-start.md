## Task
# relay-product-slug · relay-product-slug · open
Goal: The web storefront needs URL-friendly handles for catalogue items. Give each catalogue item a read-only property that holds its handle.
Workspace: /home/op/bench-work/nb-k/ws/bfp448b-relay-product-slug-av-1/relay-product-slug
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
    __init__.py
    cli.py
    config.py
    errors.py
    events.py
    ledger.py
    models.py
    money.py
    … +7 more
  tests/ (7 files)
    conftest.py
    test_models.py
    test_money.py
    test_pricing.py
    test_report.py
    test_store.py
    test_text.py

## Code
- sym:10962 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:10988 Order (tallyho/models.py:64-109)
  class Order:
- sym:10993 Order.item_count (tallyho/models.py:95-96)
  def item_count(self) -> int:
- sym:11034 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
  ORDER_COLUMNS = ["id", "customer", "status", "items", "subtotal", "total", "currency"]
- sym:10985 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:10978 Ledger.balances (tallyho/ledger.py:46-50)
  def balances(self) -> dict[str, Money]:
- sym:11037 orders_to_csv (tallyho/report/csv_export.py:26-32)
  def orders_to_csv(orders: list[Order]) -> str:
- sym:10960 main (tallyho/cli.py:31-42)
  def main(argv: list[str] | None = None) -> int:
- sym:10961 Config (tallyho/config.py:15-20)
  class Config:
- sym:10969 ConfigError (tallyho/errors.py:28-29)
  class ConfigError(TallyError):
- sym:10989 Order.currency (tallyho/models.py:73-74)
  def currency(self) -> str:
- sym:11103 test_add_merges_lines (tests/test_models.py:7-10)
  def test_add_merges_lines(order, mug):

---
tokens: 563/800
