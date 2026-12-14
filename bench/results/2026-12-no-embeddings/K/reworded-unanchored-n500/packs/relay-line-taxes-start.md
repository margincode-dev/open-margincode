## Task
# relay-line-taxes · relay-line-taxes · open
Goal: Receipts must show the levy on every item row. Give the priced basket a list attribute of (sku, levy) pairs, one for each levied row in sequence (exempt rows are left out), filled in where the price breakdown is computed.
Workspace: /home/op/bench-work/nb-k/ws/bfp4899-relay-line-taxes-av-1/relay-line-taxes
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
- sym:12200 render_table (tallyho/report/table.py:8-19)
  def render_table(headers: list[str], rows: list[list[str]], align: list[str] | None = None) -> str:
- sym:12150 Order (tallyho/models.py:64-109)
  class Order:
- sym:12198 rows_to_csv (tallyho/report/csv_export.py:18-23)
  def rows_to_csv(headers: list[str], rows: list[list[object]]) -> str:
- sym:12199 orders_to_csv (tallyho/report/csv_export.py:26-32)
  def orders_to_csv(orders: list[Order]) -> str:
- sym:12239 iter_records (tallyho/store/scan.py:10-20)
  def iter_records( store: RecordStore, collection: str, where: Callable[[dict], bool] | None = None, page_size: int = 100, ) -> Iterator[dict]:
- sym:12155 Order.item_count (tallyho/models.py:95-96)
  def item_count(self) -> int:
- sym:12125 TallyError (tallyho/errors.py:4-5)
  class TallyError(Exception):
- sym:12205 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:12120 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:12190 Quote.lines (tallyho/pricing/quote.py:23-27)
  def lines(self) -> list[str]:
- sym:12197 _cell (tallyho/report/csv_export.py:11-15)
  def _cell(value: object) -> str:
- sym:12242 pad (tallyho/text.py:22-30)
  def pad(text: str, width: int, align: str = "left") -> str:

---
tokens: 649/800
