## Task
# relay-quote-split · relay-quote-split · open
Goal: Customers want to split a bill evenly between several payers. Add `Quote.split(parts)`, returning what each of the `parts` payers pays, as a list of Money. Raise ValidationError when parts is less than 1.
Workspace: /home/op/bench-work/nb-k/ws/bfp3817-relay-quote-split-av-1/relay-quote-split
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
- rec:7881b6bd note, open: The repr of objects around `ValidationError.__init__` shows up in logs, so keep it short and free of large nested data.
  anchors: tallyho/errors.py:ValidationError.__init__
- rec:a524b797 attempt, open: Wrapping `ValidationError` in a bare try/except with a retry loop hid the real error and made the suite hang on the second pass.
  anchors: tallyho/errors.py:ValidationError
- rec:176247d5 decision, open: New optional parameters of `ValidationError` are keyword-only (after *…

## Code
- sym:6191 Money.allocate (tallyho/money.py:63-68)
  def allocate(self, parts: int) -> list[Money]:
- sym:6208 PercentDiscount.__post_init__ (tallyho/pricing/discounts.py:30-32)
- sym:6150 ValidationError (tallyho/errors.py:8-17)
- sym:6183 Money (tallyho/money.py:22-83)
- sym:6161 Ledger (tallyho/ledger.py:24-53)
- sym:6207 PercentDiscount (tallyho/pricing/discounts.py:27-35)
- sym:6213 Quote (tallyho/pricing/quote.py:16-27)
- sym:6214 Quote.lines (tallyho/pricing/quote.py:23-27)
- sym:6149 TallyError (tallyho/errors.py:4-5)

---
tokens: 704/800
omitted 165 lower-ranked items (expand an id for detail):
- tallyho/events.py
- repo map: .gitignore README.md pyproject.toml tallyho/ tests/ (35 files)
- rec:88a761fe note, open: Benchmarks for `ValidationError` are in a separate, manual job; the un…
- rec:31b81dd2 attempt, open: Adding type: ignore comments around `check_email` to quiet the checker…
- rec:942621e5 attempt, open: Wrapping `Money.allocate` in a bare try/except with a retry loop hid t…
- rec:4e28e061 attempt, open: Tried calling `check_email` twice to force a refresh; the second call…
- … and 159 more
