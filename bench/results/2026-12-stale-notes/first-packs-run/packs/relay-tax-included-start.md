## Task
# relay-tax-included · relay-tax-included · open
Goal: Shelf prices include tax. Add `TaxTable.tax_included(gross, region)`: given `gross`, a price as Money that already includes the tax of `region`, return the part of it that is tax, as Money.
Workspace: /srv/bench-work/ws/bfp4268-relay-tax-included-av-1/relay-tax-included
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
- sym:390 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:389 Config (tallyho/config.py:15-20)
  class Config:
- sym:386 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:459 TaxTable (tallyho/pricing/tax.py:12-26)
  class TaxTable:
- sym:461 TaxTable.tax (tallyho/pricing/tax.py:25-26)
  def tax(self, amount: Money, region: str) -> Money:
- sym:410 Product (tallyho/models.py:23-35)
  class Product:
- sym:458 quote_order (tallyho/pricing/quote.py:30-53)
  def quote_order( order: Order, coupons: CouponBook | None = None, taxes: TaxTable | None = None, today: date | None = None, ) -> Quote:
- sym:460 TaxTable.rate (tallyho/pricing/tax.py:19-23)
  def rate(self, region: str) -> Decimal:
- sym:416 OrderLine.subtotal (tallyho/models.py:59-60)
  def subtotal(self) -> Money:
- sym:462 default_tax_table (tallyho/pricing/tax.py:29-39)
  def default_tax_table() -> TaxTable:
- sym:414 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:407 Ledger.balances (tallyho/ledger.py:46-50)
- sym:406 Ledger.record_sale (tallyho/ledger.py:37-44)
- sym:388 main (tallyho/cli.py:31-42)
- sym:397 ConfigError (tallyho/errors.py:28-29)
- sym:418 Order.currency (tallyho/models.py:73-74)
- sym:446 CouponBook.get (tallyho/pricing/coupons.py:49-50)

---
tokens: 675/800
