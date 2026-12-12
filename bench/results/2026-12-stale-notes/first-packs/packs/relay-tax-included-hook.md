## Task
# relay-tax-included · relay-tax-included · open
Goal: Shelf prices include tax. Add `TaxTable.tax_included(gross, region)`: given `gross`, a price as Money that already includes the tax of `region`, return the part of it that is tax, as Money.
Workspace: /srv/bench-work/ws/bfp7bac-relay-tax-included-av-1/relay-tax-included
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
- sym:459 TaxTable (tallyho/pricing/tax.py:12-26)
  class TaxTable:
- sym:461 TaxTable.tax (tallyho/pricing/tax.py:25-26)
  def tax(self, amount: Money, region: str) -> Money:
- sym:458 quote_order (tallyho/pricing/quote.py:30-53)
  def quote_order( order: Order, coupons: CouponBook | None = None, taxes: TaxTable | None = None, today: date | None = None, ) -> Quote:
- sym:460 TaxTable.rate (tallyho/pricing/tax.py:19-23)
  def rate(self, region: str) -> Decimal:
- sym:462 default_tax_table (tallyho/pricing/tax.py:29-39)
  def default_tax_table() -> TaxTable:
- sym:389 Config (tallyho/config.py:15-20)
  class Config:
- sym:390 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:386 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:406 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:416 OrderLine.subtotal (tallyho/models.py:59-60)
  def subtotal(self) -> Money:
- sym:417 Order (tallyho/models.py:64-111)
  class Order:
- sym:418 Order.currency (tallyho/models.py:73-74)
  def currency(self) -> str:

---
tokens: 608/800
