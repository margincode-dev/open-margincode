## Task
# relay-order-ids · relay-order-ids · open
Goal: Add `Repository.next_order_id()`, which returns the id to give a new order.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-order-ids-av-1/relay-order-ids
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
- sym:5905 Repository.order (tallyho/repository.py:57-59)
  def order(self, oid: str) -> Order:
- sym:5904 Repository.save_order (tallyho/repository.py:54-55)
  def save_order(self, o: Order) -> None:
- sym:5906 Repository._order_from_record (tallyho/repository.py:61-70)
  def _order_from_record(self, r: dict) -> Order:
- sym:5907 Repository.orders (tallyho/repository.py:72-74)
  def orders(self, status: OrderStatus | None = None) -> list[Order]:
- sym:5897 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:5908 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:5813 cmd_export (tallyho/cli.py:26-28)
  def cmd_export(repo: Repository, args: argparse.Namespace) -> int:
- sym:5834 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:5880 apply_discounts (tallyho/pricing/discounts.py:46-67)
  def apply_discounts(subtotal: Money, discounts: list[Discount]) -> tuple[Money, list[tuple[str, Money]]]:
- sym:5902 Repository.save_customer (tallyho/repository.py:48-49)
  def save_customer(self, c: Customer) -> None:
- sym:5842 Order (tallyho/models.py:64-109)
  class Order:
- sym:5848 Order.to_dict (tallyho/models.py:98-109)
  def to_dict(self) -> dict:
- sym:5871 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:
- sym:5883 quote_order (tallyho/pricing/quote.py:30-53)
- sym:5972 test_list_page_cursor (tests/test_store.py:20-25)
  def test_list_page_cursor(store):

---
tokens: 658/800
