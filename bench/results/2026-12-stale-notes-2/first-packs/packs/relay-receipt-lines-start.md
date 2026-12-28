## Task
# relay-receipt-lines · relay-receipt-lines · open
Goal: Receipts are printed on a narrow printer. Add `render_receipt(items, width=32)` to `tallyho.report.table`: `items` is a list of `(name, price)`, `price` a Money. Return one line per item, joined with "\n": each line exactly `width` characters, the name at the left and `str(price)` at the right with at least one space between. A name too long for its line is shortened to fit, ending in "…".
Workspace: /tmp/v2home/bench-work/ws/bfp599f-relay-receipt-lines-av-1/relay-receipt-lines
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
- sym:555 render_table (tallyho/report/table.py:8-19)
  def render_table(headers: list[str], rows: list[list[str]], align: list[str] | None = None) -> str:
- sym:472 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:504 Order (tallyho/models.py:64-109)
  class Order:
- sym:551 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
  ORDER_COLUMNS = ["id", "customer", "status", "items", "subtotal", "total", "currency"]
- sym:553 rows_to_csv (tallyho/report/csv_export.py:18-23)
  def rows_to_csv(headers: list[str], rows: list[list[object]]) -> str:
- sym:498 Product (tallyho/models.py:23-35)
  class Product:
- sym:554 orders_to_csv (tallyho/report/csv_export.py:26-32)
  def orders_to_csv(orders: list[Order]) -> str:
- sym:474 main (tallyho/cli.py:31-42)
  def main(argv: list[str] | None = None) -> int:
- sym:544 Quote.lines (tallyho/pricing/quote.py:23-27)
  def lines(self) -> list[str]:
- sym:560 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:564 Repository.products (tallyho/repository.py:44-46)
  def products(self, category: str | None = None) -> list[Product]:
- sym:632 test_render_table (tests/test_report.py:4-6)
  def test_render_table():

---
tokens: 662/800
