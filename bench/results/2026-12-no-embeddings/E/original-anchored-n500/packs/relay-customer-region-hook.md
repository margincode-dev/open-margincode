## Task
# relay-customer-region · relay-customer-region · open
Goal: Customer regions are never checked, so typos such as "us-ca" end up in the store. Validate the region when a Customer is created and raise ValidationError (with field "region") for an invalid one.
Workspace: /home/op/bench-work/nb-e/ws/bfp50fc-relay-customer-region-av-1/relay-customer-region
Changed (0): nothing yet

## Map
- tallyho/errors.py
- tallyho/ledger.py
- tallyho/models.py
- tallyho/money.py
- tallyho/pricing/coupons.py
- tallyho/pricing/discounts.py
- tallyho/store/jsonfile.py
- tallyho/store/memory.py
- tallyho/validate.py
- tallyho/workflow.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:8abd69d7 decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
  anchors: tallyho/validate.py:check_region
- rec:e0632efa attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:e955ed66 decision, open: New optional parameters of `ValidationError` are keyword-only (after *…

## Code
- sym:1958 check_region (tallyho/validate.py:24-26)
  def check_region(region: str) -> None:
- sym:1960 parse_quantity (tallyho/validate.py:34-42)
- sym:1956 check_sku (tallyho/validate.py:14-16)
- sym:1957 check_email (tallyho/validate.py:19-21)
- sym:1959 require_positive (tallyho/validate.py:29-31)
- sym:1852 Product.__post_init__ (tallyho/models.py:30-35)
- sym:1834 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:1858 Order (tallyho/models.py:64-109)
  class Order:
- sym:1851 Product (tallyho/models.py:23-35)
- sym:1955 _REGION (tallyho/validate.py:11-11)

---
tokens: 707/800
omitted 190 lower-ranked items (expand an id for detail):
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:ff37999d note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:6976e42b attempt, open: Tried calling `check_sku` twice to force a refresh; the second call re…
- rec:52492061 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests th…
- rec:cd9e964c attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the secon…
- … and 183 more
