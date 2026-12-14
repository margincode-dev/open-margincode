## Task
# relay-customer-region · relay-customer-region · open
Goal: Customer regions are never checked, so typos such as "us-ca" end up in the store. Validate the region when a Customer is created and raise ValidationError (with field "region") for an invalid one.
Workspace: /home/op/bench-work/nb-e/ws/bfp59a9-relay-customer-region-av-1/relay-customer-region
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
- rec:bc342048 decision, open: Errors about customer data must not echo the rejected value: they are logged and sent to support. Say what is wrong ("invalid region"), set field=, never include the value.
- rec:ff3aabde attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/errors.py:ValidationError
- rec:2314151b decision, open: New optional parameters of `ValidationError` are keyword-only (after *…

## Code
- sym:5278 check_region (tallyho/validate.py:24-26)
  def check_region(region: str) -> None:
- sym:5280 parse_quantity (tallyho/validate.py:34-42)
- sym:5276 check_sku (tallyho/validate.py:14-16)
- sym:5277 check_email (tallyho/validate.py:19-21)
- sym:5279 require_positive (tallyho/validate.py:29-31)
- sym:5172 Product.__post_init__ (tallyho/models.py:30-35)
- sym:5154 ValidationError (tallyho/errors.py:8-17)
- sym:5178 Order (tallyho/models.py:64-109)
- sym:5171 Product (tallyho/models.py:23-35)
- sym:5275 _REGION (tallyho/validate.py:11-11)

---
tokens: 704/800
omitted 186 lower-ranked items (expand an id for detail):
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:afa51443 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:0388d0cf attempt, open: Tried calling `check_sku` twice to force a refresh; the second call re…
- rec:e8efe248 attempt, open: Caching what `check_sku` returns in a module-level dict broke tests th…
- rec:fee45117 attempt, open: Tried calling `Ledger.record_sale` twice to force a refresh; the secon…
- … and 179 more
