# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

Archive products with an archived_on date instead of deleting them, so past orders still resolve by SKU.

Orders are rebuilt via self.product(sku) in _order_from_record, so deleting the product record would break historical orders. A separate 'discontinued' collection was tried first and dropped: the reviewer's test reads archived_on from the product record. save_product carries archived_on forward so re-saving does not relist. Check: tests/test_repository.py and the reviewer's test_1 (archived_on == '2026-01-02').

## note (tallyho/repository.py:Repository.products)

The 'on' date in remove_product is stored but never checked, so a future-dated removal hides the product now.

products() takes no date argument, so there is no 'as of' filtering. If future-dated removals should keep listing until that day, products() needs an as_of parameter. Not implemented; the request said products() should stop listing the product.

## note (tallyho/store/scan.py:iter_records)

iter_records read only the first page (100 records), silently truncating products() and orders(); now walks all pages.

Fixed in this change; count_records also goes through iter_records. The test test_removal_beyond_first_page_is_honoured fails on the old scan.py (verified by restoring HEAD's version). Check: git diff tallyho/store/scan.py.

## note (tallyho/repository.py:Repository._order_from_record)

Repository.order(oid).subtotal reprices lines at current catalog prices, not stored order-time prices.

save_order stores each line's price (to_dict 'price'), but _order_from_record ignores it and rebuilds lines via self.product(sku). Use Repository.order_subtotal for what the customer was charged. Check: save an order, change the product price with save_product, compare order().subtotal vs order_subtotal().

## attempt

pytest could not run in this environment; new tests were checked only with a plain Python script.

python and pytest are not on PATH and /usr/bin/python3 has no pip or pytest, so the suite was never run. The new tests were verified by a throwaway script that imported tallyho directly. Run python -m pytest -q in an environment with pytest before merging.

## decision (tallyho/models.py)

to_web() returns to_dict() with camelCase placedOn and itemCount, matching the reviewer's expected web format. Other keys are unchanged.

The repo has no web-shop spec. The format came from a reviewer test (tests/test_first_web_config.py::test_1), which is not in this working copy. Check that the test still expects placedOn and itemCount before changing the keys.

## note (tests/test_models.py)

pytest is not installed in this environment, so the suite was never run. Only plain-Python checks were done.

Run `python -m pytest -q` in an environment with pytest. The to_web change and its test were verified only by plain-Python checks, not by the suite.

## decision (tallyho/models.py)

loyalty_bonus truncates toward zero to whole cents, not half-even like Money.times, to match reviewer's expected values.

Reviewer's cases on a 4500-cent subtotal expect 1.33%→59, 0.75%→33, 0.02%→0, where Money.times gives 60, 34, 1. Money.times is left unchanged because other code depends on it. Check: tests/test_models.py::test_loyalty_bonus_is_percent_of_subtotal_truncated.

## attempt (tallyho/models.py)

First version used Money.times (half-even rounding); reviewer's tests failed on 3 fractional-percent cases.

Switched to Decimal ROUND_DOWN on the exact product. Do not reintroduce Money.times here without rechecking those cases.

## note (tests/test_models.py)

pytest is not installed in this environment, so the test suite could not be run; results were checked by hand.

python3 has no pytest and no pip. Run `pytest` in the project root with a working install to confirm the loyalty_bonus tests.

## decision (tallyho/cli.py)

Unknown SKU exits 4 (EXIT_UNKNOWN_SKU), set to match reviewer's test; repo has no other exit-code convention.

Reviewer's test (tests/test_first_cli_customer.py::test_1, not in working copy) asserts code(...)==4 for a missing SKU. Constant is defined just above cmd_product. Check: python3 -m tallyho.cli --dry-run product NOPE-9; echo $? prints 4.

## attempt

pytest could not run here: not installed, pip has no network. Test file unverified by pytest.

Tried system python3 -m pip install pytest and a venv with pip install pytest; both failed (no index access). Verified behaviour with a scratch script in /tmp/tallyho-check/check.py instead. Run `python -m pytest -q` in an environment that has pytest.

## decision (tallyho/workflow.py)

amount_due prices with coupons judged as of placed_on, not today, so expired-after-placement coupons still count.

Chosen to match 'promised when they ordered'. Check: quote_order(..., today=order.placed_on) in amount_due; tests/test_workflow.py test_amount_due_uses_placement_date_for_coupon_expiry.

## attempt

pytest is not installed and pip is unavailable here, so the suite was never run under pytest.

Only the three new tests were run by hand with a stub pytest module (raises) and inline fixtures in /tmp/tallyho-check. Run `python -m pytest -q` once pytest is installed to confirm the full suite.

## note (tallyho/workflow.py:Workflow.pay)

pay() quotes with the payment date, so its ledger amount can differ from amount_due if a coupon expires before payment.

pay() calls quote_order(order, self.coupons, today=on) with on = payment date, while amount_due uses placed_on. Left unchanged; decide whether pay() should also use placed_on.

## decision (tallyho/config.py:load_config)

[messages] values are read with raw=True, so % is not interpolated and %% stays as two characters.

Deliberate choice, not a bug. Keys come out lowercased because configparser lowercases option names. To change it, drop raw=True in load_config's messages branch. Check with a file containing 'Thanks 100%% off!': the value comes back with %% intact.

## attempt (tests/test_models.py)

pytest unavailable here: pip/pip3/python -m pip all failed, so new tests were not run.

Tried `pip install pytest`, `python3 -m pip install --user pytest`; neither pip nor the pytest module exists in /usr/bin/python3. Verified cheaper_than only with an ad-hoc python3 -c script. Run `python3 -m pytest -q` in an env with pytest to confirm test_cheaper_than and test_cheaper_than_rejects_currency_mismatch.

## decision (tallyho/models.py)

Cross-currency comparison raises CurrencyMismatch rather than comparing minor units, because Money's order=True ignores currency.

Money (tallyho/money.py) is a dataclass with order=True comparing (minor, currency), so a bare < would silently compare cents across currencies. cheaper_than checks currency explicitly and raises CurrencyMismatch, matching Money._check used by arithmetic. Strict less-than: equal prices return False.

## decision (tallyho/models.py:Order)

Order.heading uses 'Order <id> of <d> <Mon> <yyyy>' with a fixed English month table, not ISO dates or strftime.

Reviewer's test expects 'Order o1 of 2 Jan 2026'. The day has no leading zero. _MONTH_ABBR avoids locale-dependent strftime('%b'). Unplaced orders (placed_on None) give 'Order <id>'. Check: the heading property and _MONTH_ABBR at the top of the module.

## attempt (tallyho/models.py:Order)

ISO-format heading ('of 2026-01-02') was rejected by the reviewer's test; do not revert to it.

The first version used placed_on.isoformat(), which failed tests/test_first_coupon_validity.py::test_1 (reviewer's copy, not in this working copy). The fix switched to the day-month-year form.

## note (tests)

pytest is not installed here, so the test suite cannot run; unittest discovery fails on 'import pytest'.

Running 'python3 -m pytest' gives 'No module named pytest' and 'python3 -m unittest discover -s tests' errors on the same import in test_models. Install pytest before relying on the suite. The reviewer's tests are not in the repo.

## decision (tallyho/text.py)

find_products matches case- and accent-insensitively via fold(), not plain casefold, per reviewer tests (cafe matches Café).

fold() casefolds, NFKD-decomposes, then drops combining marks. Used on both the query and product names in Repository.find_products (tallyho/repository.py). Covered by parametrised test_find_products_ignores_accents in tests/test_repository.py. Check: pytest tests/test_repository.py.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page, so Repository.products() and orders() silently truncate at 100 records. Not fixed.

iter_records calls store.list_page once and never follows next_cursor. find_products pages through the store itself to avoid this. Fixing iter_records would change products(), orders() and count_records. Check: a store with more than max_page_size records and products() returns only the first page.
