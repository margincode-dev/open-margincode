## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the levy on every item row. Give the priced basket a list attribute of (sku, levy) pairs, one for each levied row in sequence (exempt rows are left out), filled in where the price breakdown is computed.
Workspace: /home/op/bench-work/nb-e/ws/bfp5e2c-relay-line-taxes-av-1/relay-line-taxes
Changed (0): nothing yet

## Map
- repo map (35 files):
  .gitignore
  README.md
  pyproject.toml
  tallyho/ (25 files)
  tests/ (7 files)

## Code
- sym:7170 Order (tallyho/models.py:64-109)
  class Order:
- sym:7140 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:7220 render_table (tallyho/report/table.py:8-19)
  def render_table(headers: list[str], rows: list[list[str]], align: list[str] | None = None) -> str:
- sym:7143 Config (tallyho/config.py:15-20)
  class Config:
- sym:7218 rows_to_csv (tallyho/report/csv_export.py:18-23)
  def rows_to_csv(headers: list[str], rows: list[list[object]]) -> str:
- sym:7167 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:7219 orders_to_csv (tallyho/report/csv_export.py:26-32)
  def orders_to_csv(orders: list[Order]) -> str:
- sym:7169 OrderLine.subtotal (tallyho/models.py:59-60)
  def subtotal(self) -> Money:
- sym:7259 iter_records (tallyho/store/scan.py:10-20)
  def iter_records( store: RecordStore, collection: str, where: Callable[[dict], bool] | None = None, page_size: int = 100, ) -> Iterator[dict]:
- sym:7141 cmd_export (tallyho/cli.py:26-28)
  def cmd_export(repo: Repository, args: argparse.Namespace) -> int:
- sym:7175 Order.item_count (tallyho/models.py:95-96)
- sym:7145 TallyError (tallyho/errors.py:4-5)
- sym:7163 Product (tallyho/models.py:23-35)
  class Product:
- sym:7162 OrderStatus (tallyho/models.py:14-19)
- sym:7225 Repository (tallyho/repository.py:32-74)
- sym:7210 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:7217 _cell (tallyho/report/csv_export.py:11-15)
- sym:7262 pad (tallyho/text.py:22-30)
- sym:7296 test_render_table (tests/test_report.py:4-6)

---
tokens: 676/800
