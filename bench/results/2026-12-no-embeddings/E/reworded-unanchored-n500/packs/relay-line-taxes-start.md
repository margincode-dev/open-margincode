## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the levy on every item row. Give the priced basket a list attribute of (sku, levy) pairs, one for each levied row in sequence (exempt rows are left out), filled in where the price breakdown is computed.
Workspace: /home/op/bench-work/nb-e/ws/bfp6b19-relay-line-taxes-av-1/relay-line-taxes
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Code
- sym:12150 Order (tallyho/models.py:64-109)
  class Order:
- sym:12189 Quote (tallyho/pricing/quote.py:16-27)
  class Quote:
- sym:12200 render_table (tallyho/report/table.py:8-19)
  def render_table(headers: list[str], rows: list[list[str]], align: list[str] | None = None) -> str:
- sym:12120 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:12195 default_tax_table (tallyho/pricing/tax.py:29-39)
  def default_tax_table() -> TaxTable:
- sym:12198 rows_to_csv (tallyho/report/csv_export.py:18-23)
  def rows_to_csv(headers: list[str], rows: list[list[object]]) -> str:
- sym:12196 ORDER_COLUMNS (tallyho/report/csv_export.py:8-8)
  ORDER_COLUMNS = ["id", "customer", "status", "items", "subtotal", "total", "currency"]
- sym:12199 orders_to_csv (tallyho/report/csv_export.py:26-32)
  def orders_to_csv(orders: list[Order]) -> str:
- sym:12191 quote_order (tallyho/pricing/quote.py:30-53)
- sym:12239 iter_records (tallyho/store/scan.py:10-20)
- sym:12155 Order.item_count (tallyho/models.py:95-96)
  def item_count(self) -> int:
- sym:12125 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:12202 product_from_record (tallyho/repository.py:19-21)
  def product_from_record(r: dict) -> Product:
- sym:12123 Config (tallyho/config.py:15-20)
- sym:12205 Repository (tallyho/repository.py:32-74)
- sym:12190 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:12197 _cell (tallyho/report/csv_export.py:11-15)
- sym:12242 pad (tallyho/text.py:22-30)
- sym:12276 test_render_table (tests/test_report.py:4-6)

---
tokens: 675/800
