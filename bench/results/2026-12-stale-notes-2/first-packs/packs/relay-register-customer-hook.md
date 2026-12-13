## Task
# relay-register-customer · relay-register-customer · open
Goal: Add `Repository.register(cid, name, email, region="US-CA")`: create the customer, save it and return it. An invalid email is refused with `ValidationError`, and then nothing is saved.
Workspace: /tmp/v2home/bench-work/ws/bfp599f-relay-register-customer-av-1/relay-register-customer
Changed (0): nothing yet

## Map
- tallyho/errors.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py
- tests/test_models.py
- tallyho/events.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:d759e61a decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
  anchors: tallyho/validate.py:check_region
- rec:f54a821b attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n))…

## Code
- sym:840 check_email (tallyho/validate.py:19-21)
- sym:841 check_region (tallyho/validate.py:24-26)
- sym:713 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:793 customer_to_record (tallyho/repository.py:24-25)
- sym:794 customer_from_record (tallyho/repository.py:28-29)
- sym:795 Repository (tallyho/repository.py:32-74)
  class Repository:
- sym:801 Repository.customer (tallyho/repository.py:51-52)
- sym:735 Customer (tallyho/models.py:39-47)
  class Customer:
- sym:800 Repository.save_customer (tallyho/repository.py:48-49)
- sym:712 TallyError (tallyho/errors.py:4-5)
- sym:734 Product.__post_init__ (tallyho/models.py:30-35)
- sym:741 Order.add (tallyho/models.py:76-84)

---
tokens: 711/800
omitted 39 lower-ranked items (expand an id for detail):
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:e154ac8a attempt, open: Currencies have different minor units (JPY 0 decimals, KWD 3). A fixed…
- rec:03fcb441 decision, open: Product slugs are the slugified SKU and name together: MUG-1 "Blue mug…
- rec:fd69e4de decision, open: EventBus.publish calls the event's own handlers, then every handler su… (changed since recorded)
- sym:742 Order.remove (tallyho/models.py:86-89)
- sym:747 _exponent (tallyho/money.py:14-18)
- … and 33 more
