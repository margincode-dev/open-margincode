## Task
# relay-quote-split · relay-quote-split · open
Goal: Customers want to split a bill evenly between several payers. Add `Quote.split(parts)`, returning what each of the `parts` payers pays, as a list of Money. Raise ValidationError when parts is less than 1.
Workspace: /home/op/bench-work/nb-k/ws/bfp2fd6-relay-quote-split-av-1/relay-quote-split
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
- tests/test_models.py

## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:d63c2624 attempt, open: Splitting Money by multiplying with 1/n (total.times(Decimal(1) / n)) drops or adds cents, so the parts stop adding up to the total. Money.allocate(n) splits exactly.
  anchors: tallyho/money.py:Money.allocate
- rec:18f1b279 note, open: The repr of objects around `ValidationError.__init__` shows up in logs…
- rec:e8575649 decision, open: Errors about customer data must not echo the rejected value: they are…

## Code
- sym:2871 Money.allocate (tallyho/money.py:63-68)
- sym:2888 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
  def __post_init__(self) -> None:
- sym:2830 ValidationError (tallyho/errors.py:8-17)
  class ValidationError(TallyError):
- sym:2863 Money (tallyho/money.py:22-83)
- sym:2841 Ledger (tallyho/ledger.py:24-53)
- sym:2887 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:2893 Quote (tallyho/pricing/quote.py:16-27)
- sym:2894 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:2829 TallyError (tallyho/errors.py:4-5)

---
tokens: 723/800
omitted 170 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:be1d32be attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid…
- rec:350011b9 decision, open: New optional parameters of `ValidationError` are keyword-only (after *…
- rec:cb714312 note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:79977165 attempt, open: Adding type: ignore comments around `check_email` to quiet the checker…
- rec:a8484ada attempt, open: Wrapping `Money.allocate` in a bare try/except with a retry loop hid t…
- … and 163 more
