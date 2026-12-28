# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

Removal soft-deletes: record kept with archived_on, so old orders still resolve the product via product(sku).

remove_product stamps r['archived_on'] instead of deleting, because order() looks each line's product up by SKU. products(category, on) hides a product once archived_on <= on (default today). Check: tests/test_repository.py. Caveat: save_product rebuilds the record from Product, which has no archived_on field, so re-saving a removed product silently un-archives it. Not fixed.

## attempt (tests)

pytest is not installed here and pip/python3 -m pip are unavailable, so the suite was never run in this environment.

Tried python3 -m pytest, pip install, and python3 -m pip --user; all failed. A stand-in driver at /tmp/tallyho-check/run.py ran the new test functions only. Run `python -m pytest -q` in a real environment before trusting the change.

## attempt (tallyho/repository.py:Repository)

Tests not run: pytest unavailable; pip and python -m pip missing, so only a stdlib smoke script ran.

Installing pytest failed (no pip, no python). Smoke checks of order_subtotal passed with python3 -I from a scratch dir. Rerun `python -m pytest -q` in an environment that has pytest before trusting the change.

## decision (tallyho/repository.py)

order_subtotal reads stored line prices, not the live catalog, because order() reprices at current prices.

Saved order records keep per-line price and currency from placement time; Repository.order() rebuilds lines via self.product(), so its subtotal drifts with catalog changes. See Order.to_dict in models.py. Support must use order_subtotal for what was charged. Legacy records lacking line currency fall back to the catalog product's currency.

## note (tallyho/repository.py:Repository.order)

Pre-existing: loaded orders and quote_order use current catalog prices, not charged prices; not fixed.

Repository._order_from_record rebuilds OrderLine from the current product, so order(oid).subtotal and pricing/quote.quote_order can differ from the amount charged. Left as-is; order_subtotal is the charged-amount path. Discounts and tax are not stored on the order, so neither reflects what was charged.

## decision (tallyho/models.py)

to_web() uses camelCase keys placedOn and itemCount, matching the reviewer's expected output; to_dict() keeps snake_case.

to_web() starts from to_dict(), renames placed_on to placedOn and adds itemCount. The shape was taken from a reviewer's failing test (tests/test_first_web_config.py, not in this working copy). Check that test first if the web shape changes.

## attempt (tests/test_models.py)

Test suite was never run: pytest is not installed and pip is unavailable in this environment.

Only python3 at /usr/bin/python3 (3.13) is present, with no pytest or pip. The to_web tests (test_to_web_uses_camel_case) were checked only by a manual script. Run `python3 -m pytest -q` once pytest is available.

## decision (tallyho/models.py)

loyalty_bonus truncates to whole cents (ROUND_DOWN), not Money.times' half-even rounding; matches reviewer's expected values.

Reviewer expects 1.33% of 4500 cents = 59 and 0.75% of 4500 = 33, i.e. truncation. Money.times rounds half-even (would give 60 and 34). Truncation is also consistent with the integer // used in pricing/quote.py. Check the parametrized test_loyalty_bonus_truncates in tests/test_models.py.

## note (tests/test_models.py)

pytest is not installed in this environment; the suite has not been run here, only the assertions checked by hand.

Run `pytest` in the repo root before relying on the change. The reviewer's test file tests/test_first_store_credit.py is not in the working copy and was not run here.

## decision (tallyho/cli.py)

Unknown-SKU exit status is 4, taken from a reviewer's test; the repo documents no exit-code convention.

Chosen to match tests/test_first_cli_customer.py (not in the working copy), which asserts 4. No other exit codes are defined in the repo. If the till expects a different status, change the constant and tests/test_cli.py.

## note

Tests need pytest, which the system python3 lacks; run them in a venv.

`python` is not on PATH and /usr/bin/python3 has no pip or pytest. I used /tmp/tallyho-venv (python3 -m venv, then pip install pytest). Run `python -m pytest -q` with that venv's interpreter; the baseline was 23 passing.

## decision (tallyho/workflow.py)

amount_due prices coupons as of order.placed_on, not today, so expiry after placement doesn't change the promised total.

quote_order defaults today to date.today() when not given, so pay()-style pricing would drop coupons that expired after the order was placed. amount_due passes today=order.placed_on and raises ValidationError if placed_on is None. Check: tests/test_workflow.py::test_amount_due_judges_coupons_as_of_placement.

## note

Suite needs pytest; system python3 has no pip or pytest, so run tests from a venv.

Run `python3 -m venv <dir> && <dir>/bin/pip install pytest && <dir>/bin/python -m pytest -q` from the repo root. At the time of the change all 24 tests passed. Nothing is committed.

## decision (tallyho/config.py:load_config)

Message texts are read with raw=True so literal % signs are not treated as interpolation.

Option values in [messages] are fetched with parser.get(..., raw=True) in load_config. Without it, a '%' such as '50% off' would raise a configparser interpolation error. Check the loop near the end of load_config.

## note (tallyho/config.py:load_config)

Message names are lowercased by configparser; [DEFAULT] keys leak into messages.

configparser's default optionxform lowercases keys, so 'Footer' is stored as 'footer'. Any key under [DEFAULT] also appears in messages. Not changed; decide whether case should be preserved. Verified with a manual load of a small INI file.

## note (tallyho/config.py:Config)

pytest is not installed in this environment, so the test suite was not run after the change.

Running python3 -m pytest fails with 'No module named pytest' under /usr/bin/python3. The messages change was only smoke-tested by loading a sample INI file. Install pytest and run the suite to confirm nothing regressed.

## decision (tallyho/models.py)

cheaper_than raises CurrencyMismatch on differing currencies instead of comparing; Money's order=True would compare currency strings.

Money is a frozen dataclass with order=True, so a plain < compares (minor, currency) tuples and silently orders across currencies. cheaper_than checks price.currency first and raises CurrencyMismatch. Check: Product.cheaper_than in tallyho/models.py and the test_cheaper_than_rejects_currency_mismatch test in tests/test_models.py.

## attempt (tests/test_models.py)

pytest could not run here: not installed, and pip is missing for the system python3.

python3 -m pytest fails with 'No module named pytest'; python3 -m pip is also absent. The new cheaper_than tests were added but not run under pytest; only a plain python3 script checking the same behaviour passed. Run the suite in an environment with pytest to confirm.

## decision (tallyho/models.py:Order)

Order.heading formats the day as '2 Jan 2026' (not ISO) to match the reviewer's test; month name comes from locale.

Reviewer's test expects 'Order o1 of 2 Jan 2026'. Built via day.day, strftime('%b'), day.year to avoid non-portable %-d. Month name is locale-dependent under setlocale. Check: tests/test_models.py::test_heading_after_placing.

## note (tests/test_models.py)

System python3 has no pytest; run tests from a venv (/tmp/th-venv was used).

python3 -m pytest fails with 'No module named pytest' and pip is absent. Create a venv, pip install pytest, then run PYTHONPATH=. <venv>/bin/python -m pytest -q. Current result: 23 passed. The reviewer's tests/test_first_coupon_validity.py is not in this working copy.

## decision (tallyho/store/scan.py:iter_records)

iter_records now follows next_cursor across pages; it used to read only the first page, so products() and count_records were truncated at 100.

Changed because find_products would miss matches past the first page. Check: a MemoryStore with max_page_size=100 and 250 products should return 250 from products(). Changes results for any caller of iter_records, including count_records.

## decision (tallyho/text.py)

find_products matches case- and accent-insensitively via fold() (casefold + strip combining marks), so 'cafe' matches 'Café'.

Reviewer's failing tests required accent folding. fold() is applied to both the needle and product names in Repository.find_products. Covered by test_find_products_ignores_accents in tests/test_repository.py.

## note

pytest was not installed here, so the test suite was never run. Repository tests were run by calling functions directly; reviewer's test file was not in this copy.

Run `python -m pytest` from the project root to verify everything, including the existing store, pricing and report tests. The reviewer's tests/test_first_find_customers.py was absent from the working copy and was not run here. Nothing is committed.
