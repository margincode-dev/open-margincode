## Task
# relay-order-ids · relay-order-ids · open
Goal: Add `Repository.next_order_id()`, which returns the id to give a new order.
Workspace: /home/op/bench-work/nb-e/ws/bfp4ccd-relay-order-ids-av-1/relay-order-ids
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
- sym:833 cmd_export (tallyho/cli.py:26-28)
  def cmd_export(repo: Repository, args: argparse.Namespace) -> int:
- sym:925 Repository.order (tallyho/repository.py:57-59)
  def order(self, oid: str) -> Order:
- sym:854 OrderStatus (tallyho/models.py:14-19)
  class OrderStatus(str, Enum):
- sym:924 Repository.save_order (tallyho/repository.py:54-55)
  def save_order(self, o: Order) -> None:
- sym:859 OrderLine (tallyho/models.py:51-60)
  class OrderLine:
- sym:928 Page (tallyho/store/base.py:10-14)
  class Page:
- sym:862 Order (tallyho/models.py:64-109)
  class Order:
- sym:927 Repository.orders (tallyho/repository.py:72-74)
  def orders(self, status: OrderStatus | None = None) -> list[Order]:
- sym:851 Ledger.record_sale (tallyho/ledger.py:37-44)
  def record_sale(self, on: date, order_id: str, quote: Quote) -> None:
- sym:917 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:860 OrderLine.__post_init__ (tallyho/models.py:55-56)
- sym:926 Repository._order_from_record (tallyho/repository.py:61-70)
- sym:831 _repo (tallyho/cli.py:15-17)
- sym:900 apply_discounts (tallyho/pricing/discounts.py:46-67)
- sym:858 Customer.__post_init__ (tallyho/models.py:46-47)
- sym:868 Order.to_dict (tallyho/models.py:98-109)
- sym:891 CouponBook.get (tallyho/pricing/coupons.py:49-50)
- sym:903 quote_order (tallyho/pricing/quote.py:30-53)
- sym:930 RecordStore.put (tallyho/store/base.py:24-25)
- sym:992 test_list_page_cursor (tests/test_store.py:20-25)

---
tokens: 676/800
