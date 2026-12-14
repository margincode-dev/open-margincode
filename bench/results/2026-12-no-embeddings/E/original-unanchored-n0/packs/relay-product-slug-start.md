## Task
# relay-product-slug · relay-product-slug · open
Goal: The web shop needs URL slugs for products. Add a read-only `Product.slug` property.
Workspace: /home/op/bench-work/nb-e/ws/bfp5586-relay-product-slug-av-1/relay-product-slug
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
- sym:4345 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:4348 Order (tallyho/models.py:64-109)
  class Order:
- sym:4321 Config (tallyho/config.py:15-20)
  class Config:
- sym:4322 load_config (tallyho/config.py:23-47)
  def load_config(path: str | Path) -> Config:
- sym:4341 Product (tallyho/models.py:23-35)
  class Product:
- sym:4403 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:4407 Repository.products (tallyho/repository.py:44-46)
  def products(self, category: str | None = None) -> list[Product]:
- sym:4340 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:4405 Repository.save_product (tallyho/repository.py:38-39)
  def save_product(self, p: Product) -> None:
- sym:4342 Product.__post_init__ (tallyho/models.py:30-35)
  def __post_init__(self) -> None:
- sym:4406 Repository.product (tallyho/repository.py:41-42)
  def product(self, sku: str) -> Product:
- sym:4318 cmd_products (tallyho/cli.py:20-23)
  def cmd_products(repo: Repository, args: argparse.Namespace) -> int:
- sym:4334 Entry (tallyho/ledger.py:15-20)
  class Entry:
- sym:4320 main (tallyho/cli.py:31-42)
  def main(argv: list[str] | None = None) -> int:
- sym:4329 ConfigError (tallyho/errors.py:28-29)
  class ConfigError(TallyError):
- sym:4349 Order.currency (tallyho/models.py:73-74)
  def currency(self) -> str:
- sym:4377 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:

---
tokens: 676/800
