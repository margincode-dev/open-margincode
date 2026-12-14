## Task
# relay-product-slug · relay-product-slug · open
Goal: The web storefront needs URL-friendly handles for catalogue items. Give each catalogue item a read-only property that holds its handle.
Workspace: /home/op/bench-work/nb-k/ws/bfp4899-relay-product-slug-av-1/relay-product-slug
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
- sym:12622 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:12648 Order (tallyho/models.py:64-109)
  class Order:
- sym:12653 Order.item_count (tallyho/models.py:95-96)
  def item_count(self) -> int:
- sym:12694 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
  ORDER_COLUMNS = ["id", "customer", "status", "items", "subtotal", "total", "currency"]
- sym:12645 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:12638 Ledger.balances (tallyho/ledger.py:46-50)
  def balances(self) -> dict[str, Money]:
- sym:12697 orders_to_csv (tallyho/report/csv_export.py:26-32)
  def orders_to_csv(orders: list[Order]) -> str:
- sym:12620 main (tallyho/cli.py:31-42)
  def main(argv: list[str] | None = None) -> int:
- sym:12621 Config (tallyho/config.py:15-20)
  class Config:
- sym:12629 ConfigError (tallyho/errors.py:28-29)
  class ConfigError(TallyError):
- sym:12649 Order.currency (tallyho/models.py:73-74)
  def currency(self) -> str:
- sym:12763 test_add_merges_lines (tests/test_models.py:7-10)
  def test_add_merges_lines(order, mug):

---
tokens: 563/800
