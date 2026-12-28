## Task
# relay-forget-customer · relay-forget-customer · open
Goal: Customers can ask to be forgotten. Add `Repository.forget_customer(cid)`: afterwards the store holds neither the customer `cid` nor any order of theirs; other customers and their orders stay. Forgetting a customer the shop never stored, or one already forgotten, is fine and does nothing.
Workspace: /tmp/v2home/bench-work/ws/bfp599f-relay-forget-customer-av-1/relay-forget-customer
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
- sym:325 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:331 Repository.customer (tallyho/repository.py:51-52)
  def customer(self, cid: str) -> Customer:
- sym:330 Repository.save_customer (tallyho/repository.py:48-49)
  def save_customer(self, c: Customer) -> None:
- sym:335 Repository.orders (tallyho/repository.py:72-74)
  def orders(self, status: OrderStatus | None = None) -> list[Order]:
- sym:332 Repository.save_order (tallyho/repository.py:54-55)
  def save_order(self, o: Order) -> None:
- sym:333 Repository.order (tallyho/repository.py:57-59)
  def order(self, oid: str) -> Order:
- sym:319 orders_to_csv (tallyho/report/csv_export.py:26-32)
  def orders_to_csv(orders: list[Order]) -> str:
- sym:334 Repository._order_from_record (tallyho/repository.py:61-70)
  def _order_from_record(self, r: dict) -> Order:
- sym:265 Customer (tallyho/models.py:39-47)
  class Customer:
- sym:275 Order.to_dict (tallyho/models.py:98-109)
  def to_dict(self) -> dict:
- sym:298 CouponBook.get (tallyho/pricing/coupons.py:49-50)
  def get(self, code: str) -> Coupon | None:
- sym:310 quote_order (tallyho/pricing/quote.py:30-53)
  def quote_order( order: Order, coupons: CouponBook | None = None, taxes: TaxTable | None = None, today: date | None = None, ) -> Quote:

---
tokens: 634/800
