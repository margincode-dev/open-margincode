## Task
# relay-customer-region · relay-customer-region · open
Goal: Customer regions are never checked, so typos such as "us-ca" end up in the store. Validate the region when a Customer is created and raise ValidationError (with field "region") for an invalid one.
Workspace: /home/op/bench-work/nb-k/ws/bfp3817-relay-customer-region-av-1/relay-customer-region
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
- rec:b1f8e44a attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/errors.py:ValidationError
- rec:66f276b5 note, open: `ValidationError.__str__` reads files as UTF-8 explicitly; the platform default encoding differs on the Windows build agents.
  anchors: tallyho/errors.py:ValidationError.__str__
- rec:a4e6dda5 decision, open: New optional parameters of `ValidationError` are keyword-only (after *…

## Code
- sym:5278 check_region (tallyho/validate.py:24-26)
- sym:5280 parse_quantity (tallyho/validate.py:34-42)
- sym:5276 check_sku (tallyho/validate.py:14-16)
- sym:5277 check_email (tallyho/validate.py:19-21)
- sym:5279 require_positive (tallyho/validate.py:29-31)
- sym:5172 Product.__post_init__ (tallyho/models.py:30-35)
- sym:5154 ValidationError (tallyho/errors.py:8-17)
- sym:5178 Order (tallyho/models.py:64-109)
  class Order:
- sym:5251 JsonFileStore (tallyho/store/jsonfile.py:14-72)
- sym:5153 TallyError (tallyho/errors.py:4-5)

---
tokens: 710/800
omitted 161 lower-ranked items (expand an id for detail):
- tests/test_models.py
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:ce3b227d note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:9ba90c7a attempt, open: Adding type: ignore comments around `check_email` to quiet the checker…
- rec:aaf28b8d attempt, open: Wrapping `Money.allocate` in a bare try/except with a retry loop hid t…
- rec:8adb8801 attempt, open: Tried calling `check_email` twice to force a refresh; the second call…
- … and 154 more
