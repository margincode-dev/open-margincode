## Task
# relay-product-slug · relay-product-slug · open
Goal: The web shop needs URL slugs for products. Add a read-only `Product.slug` property.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-product-slug-av-1/relay-product-slug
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
- sym:1025 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:1028 Order (tallyho/models.py:64-109)
  class Order:
- sym:1001 Config (tallyho/config.py:15-20)
  class Config:
- sym:1002 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:1021 Product (tallyho/models.py:23-35)
  class Product:
- sym:1083 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:1087 Repository.products (tallyho/repository.py:44-46)
  def products(self, category: str | None = None) -> list[Product]:
- sym:1020 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:1085 Repository.save_product (tallyho/repository.py:38-39)
  def save_product(self, p: Product) -> None:
- sym:1022 Product.__post_init__ (tallyho/models.py:30-35)
  def __post_init__(self) -> None:
- sym:1086 Repository.product (tallyho/repository.py:41-42)
  def product(self, sku: str) -> Product:
- sym:998 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:1014 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:1000 main (tallyho/cli.py:31-42)
  def main(argv: list[str] | None = None) -> int:
- sym:1009 ConfigError (tallyho/errors.py:28-29)
  class ConfigError(TallyError):
- sym:1029 Order.currency (tallyho/models.py:73-74)
  def currency(self) -> str:
- sym:1057 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:

---
tokens: 675/800
