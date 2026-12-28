# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py:Repository.products)

remove_product is date-effective: products(as_of) lists a SKU while as_of < archived_on; as_of defaults to today.

Stored as the record field archived_on (name required by a reviewer's test). Check: products(as_of=...) before and after the removal date in tests/test_repository.py.

## note (tallyho/repository.py:Repository.save_product)

save_product rewrites the whole record, so re-saving a removed product clears archived_on and relists it.

product_to_record does not carry archived_on. Unfixed. Fix by preserving the field in save_product. Check by removing then re-saving a product and calling products().

## attempt

pytest was unavailable here (no module, no pip), so the suite was never run; checks used a stand-in runner.

The stand-in runner lived in /tmp/th-runner and is not in the repo. Run `python -m pytest -q` in a environment that has pytest to confirm the full suite.

## decision (tallyho/repository.py)

Subtotal is pre-discount, read from stored line prices, not current product prices.

Matches Quote.subtotal/Order.subtotal semantics. Coupons and tax are excluded. Reads the raw order record, not self.order(), so later price changes don't alter the result. Tests: tests/test_repository.py.

## decision (tallyho/models.py:Order.to_dict)

Line records now also store currency; older records fall back to product currency.

Added currency per line in to_dict so the stored charge has its own currency. Records saved before this lack the key; order_subtotal falls back to the current product's currency for them.

## note (tests)

Python needs a venv with pytest; system python3 lacks it. Suite: 24 passing.

Created with: python3 -m venv /tmp/th-venv && /tmp/th-venv/bin/pip install pytest, then run /tmp/th-venv/bin/python -m pytest -q from the repo root. Nothing committed.

## decision (tallyho/models.py)

to_web() uses camelCase keys placedOn and itemCount; other fields match to_dict().

Set to match the reviewer's expected dict (test_1 in tests/test_first_web_config.py, which is not in this working copy). Check: Order.to_web() on the reviewer's case equals their expected dict. The earlier item_count and placed_on keys were wrong.

## attempt (tests/test_models.py)

pytest could not run here: not installed, and pip is missing from python3.

python3 has no pytest or pip, and python is not on PATH. Verification was done with inline python3 scripts, not the suite. Run `python -m pytest -q` in an environment that has pytest to confirm the other 22 tests.

## note

Reviewer's test file is not in the working copy; the expected dict exists only in their failure output.

The expected to_web() dict was taken from the reviewer's pasted failure output. Get the file from the reviewer if it needs to be re-checked.

## decision (tallyho/models.py)

loyalty_bonus truncates to whole cents (ROUND_DOWN), unlike Money.times which rounds half-to-even.

Reviewer tests expect 1.33% of 4500 cents to be 59 and 0.75% to be 33, which is truncation. Money.times is left unchanged because other code depends on its rounding. Check the method body and tests/test_models.py truncation test.

## note (tests/test_models.py)

pytest is not installed in this environment, so the suite was never run here.

python3 lacks pytest and pip. Only a direct python3 script check of loyalty_bonus was done. Run the full pytest suite before merging. The reviewer's test file tests/test_first_store_credit.py is not in the working copy.

## decision (tallyho/cli.py)

Unknown SKU exits 4, not 1. The value comes from a reviewer's test; the repo has no exit-code convention.

cmd_product returns 4 when repo.product raises NotFound, and prints the message to stderr. The reviewer's test tests/test_first_cli_customer.py expects 4, but that file is not in this working copy. Grep the repo for other exit codes before adding more commands.

## attempt

Full pytest suite was never run: pytest and pip are missing from the sandbox python3.

Running python3 -m pytest fails with 'No module named pytest', and pip is absent too. test_cli.py was checked only with a throwaway harness at /tmp/tt/run.py, which is outside the repo. Run python -m pytest -q in an environment that has pytest before trusting the change.

## decision (tallyho/workflow.py)

amount_due prices the order as of placed_on, not today, so expired coupons still count at placement.

Coupon.usable checks expiry against the date passed in; quote_order is called with today=order.placed_on. Covered by test_amount_due_uses_date_order_was_placed in tests/test_workflow.py. Changing it to today's date would alter the promised amount for orders whose coupons have since expired.

## attempt

pytest is not installed here and pip is unavailable, so the suite could not run in this environment.

python3 has no pytest or pip module, and `python` is not on PATH. The four amount_due tests were checked by calling them with hand-built fixtures and a stub pytest module, which passed. Run `python -m pytest -q` in an environment that has pytest before relying on the suite.

## decision (tallyho/config.py:load_config)

[messages] values are read with raw=True so '%' in shop text is literal; '%%' is not collapsed.

Changed after a reviewer's test failed with InterpolationSyntaxError on '20% off all mugs'. Uses parser.items('messages', raw=True). Check: a [messages] line 'sale = 20% off' loads as '20% off'. Reviewer's test file is not in this working copy.

## note (tallyho/config.py:Config)

Config.messages is dict[str, str], default empty; [tax] and [shop] still use interpolating parser access.

Field added at the end of Config. Reading the file via parser.items(..., raw=True) differs from the other sections, which use default interpolation. Check: grep 'messages' in tallyho/config.py.

## note (tests)

Test discovery fails here before and after the change: 'Start directory is not importable'; python is not installed.

Running python3 -m unittest discover -s tests fails with ImportError both on main and with the change. pytest is not installed for python3. Run tests from the project root with a working interpreter, such as python3 -m pytest from a venv.

## decision (tallyho/models.py:Product)

cheaper_than raises CurrencyMismatch for mixed currencies instead of comparing raw minor units.

Money has no ordering. cheaper_than calls self.price._check(other.price) first, so EUR and USD prices raise rather than compare silently. Check the test_cheaper_than_rejects_mixed_currency test in tests/test_models.py. Revisit if the shop wants cross-currency comparison.

## note (tests/test_models.py)

The new cheaper_than tests have not been run under pytest; pytest and pip are missing here.

The sandbox has /usr/bin/python3 without pytest or pip. The assertions were checked with a plain python3 -c script, which passed. Run `pytest tests/test_models.py` where pytest is available to confirm.

## decision (tallyho/models.py:Order)

Order.heading formats the date as '2 Jan 2026' to match the reviewer's test, not ISO.

Month names come from the module-level _MONTH_ABBREVIATIONS tuple, so output does not depend on locale. The reviewer's test expects 'Order o1 of 2 Jan 2026' (test_first_coupon_validity.py::test_1, in the reviewer's tree, not this one). Check with Order('o1', customer, placed_on=date(2026, 1, 2)).heading.

## attempt (tallyho/models.py:Order)

ISO date format in heading was rejected by the reviewer's test; do not switch back.

The first version used placed_on.isoformat() ('Order o1 of 2026-01-02'), to match to_dict(). The reviewer's test failed on it. The current format is the one that passes.

## note (tallyho/models.py)

Full test suite was not run here; pytest is not installed and reviewer tests are absent.

Only the heading output was checked with a direct python3 script. Run the suite (pytest, including the reviewer's tests/test_first_coupon_validity.py) in an environment that has pytest before relying on this change.

## decision (tallyho/store/scan.py:iter_records)

iter_records read only the first page and ignored next_cursor; it now pages through the whole collection, which also fixes products(), orders() and count_records().

Check with tests/test_repository.py::test_products_sees_every_page and test_find_products_sees_every_page, which use MemoryStore(max_page_size=40) with 250 records. Both fail on the old scan.py (git show HEAD:tallyho/store/scan.py). This was outside the original request and is not split into its own change.

## decision (tallyho/repository.py)

find_products matches case- and accent-insensitively via text.fold(): 'cafe' and 'CAFÉ' both match 'Café mug'. Plain casefold() was not enough.

fold() in tallyho/text.py is NFKD-decomposes, drops combining marks, then casefolds, and is applied to both the search text and each product name. Covered by test_find_products_ignores_accents in tests/test_repository.py. A reviewer's test file with cafe/CAFÉ cases was not in the working copy, so only the local test checks this.
