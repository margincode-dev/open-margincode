# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

Removal is a soft delete: sets 'archived_on' on the product record so existing orders still resolve. Field name matches a reviewer test.

remove_product sets record['archived_on'] via store.put; products(as_of) hides records with archived_on <= as_of; save_product copies archived_on forward so re-saving can't relist. The name 'archived_on' is required by the reviewer's test (test_first_remove_customer.py, not in the working copy), which reads store.get('products', sku)['archived_on']. Renaming it breaks that test.

## note (tallyho/store/scan.py:iter_records)

Pre-existing bug: iter_records reads only the first page, so products() and orders() drop records past the first 100. Not fixed.

iter_records calls store.list_page once and never follows next_cursor. Fix by looping while the page has a next_cursor. Affects Repository.products and Repository.orders in any collection over max_page_size. Verify by saving 150+ products into a MemoryStore and counting products().

## note

System python3 has no pytest or pip; tests were run from a venv at /tmp/tallyho-venv (pip install pytest).

Run with /tmp/tallyho-venv/bin/python -m pytest -q from the repo root. The venv lives in /tmp and may be gone in a new session; recreate with python3 -m venv and pip install pytest. Baseline before the change was 21 passing; now 34.

## decision (tallyho/repository.py)

Subtotal uses per-line price stored on the order, not current catalog price, so later price changes don't alter it.

Order.subtotal via Repository.order() rebuilds lines from current products, so it would drift. order_subtotal reads l['price'] from the stored record. Covered by tests/test_repository.py::test_order_subtotal_uses_price_at_order_time.

## note (tallyho/repository.py)

Orders don't store currency; it is taken from the line's current catalog product, defaulting to USD when empty.

to_dict() in models.py writes only minor-unit line prices, not currency. Storing currency on the order record would remove the dependency on the product's current currency; that changes the write format, so it was not done.

## note (tests)

pytest is not installed system-wide; run tests from a venv (python3 -m venv, then pip install pytest).

Plain python3 here has no pip or pytest. Suite was run with /tmp/th-venv/bin/python -m pytest -q: 23 passed.

## decision (tallyho/models.py)

to_web() returns camelCase placedOn and itemCount, matching the reviewer's expected output; to_dict() keeps snake_case.

Chosen to match the reviewer's expected dict (tests/test_first_web_config.py, not in the working copy). Other keys are unchanged. The web shop's exact key format is not documented in this repo; check with the reviewer if it changes. Check: compare Order.to_web() with the reviewer's dict.

## note (tests/test_models.py)

The test suite was never run here: pytest is not installed, and python/pip are not on PATH (only python3, no pip).

Verified only by hand-running the sample order and the reviewer's case in python3. Run `python -m pytest -q` in an environment with pytest to confirm.

## decision (tallyho/models.py)

Bonus truncates fractional cents (not half-even like Money.times) to match reviewer's expected values; confirm with the team.

Reviewer's cases on a 4500-cent subtotal expect 1.33% -> 59, 0.75% -> 33, 0.02% -> 0, where Money.times would give 60, 34, 1. Truncation is intentional; the rest of the codebase (Money.times, PercentDiscount) rounds half to even. If the bonus should round like everything else, change the method and the expected values in tests/test_models.py together. Check: run the parametrized test_loyalty_bonus_is_percent_of_subtotal.

## attempt (tests/test_models.py)

pytest could not run here: no pytest module, no pip, no uv; the new tests were only checked by hand.

python3 (/usr/bin/python3) lacks pytest and pip; the `python` command does not exist. Tests were verified with ad-hoc PYTHONPATH=. python3 -c scripts, not by running the suite. Run `python3 -m pytest -q` in an environment that has pytest before trusting the change.

## note

Reviewer's test_1 file is not in the working copy; only its failing output was shared.

The reviewer's tests/test_first_store_credit.py was reported as failing on 1.33, 0.75 and 0.02 before the truncation fix. It is not committed or present here, so ask the reviewer for it before assuming the fix passes all of their tests.

## decision (tallyho/cli.py)

Unknown SKU in `product` exits 4, not 1; value taken from the reviewer's test, not from any repo spec.

The repo documents no exit codes. Reviewer's tests/test_first_cli_customer.py asserts 4 for an unknown SKU; that file is not in this working copy. Check there before changing the value.

## note

No python/pytest on PATH; tests ran in a venv at /tmp/tallyho-venv.

Run `/tmp/tallyho-venv/bin/python -m pytest -q` (23 pass). That venv is outside the repo and may be gone; recreate with `python3 -m venv` and `pip install pytest`.

## decision (tallyho/workflow.py)

amount_due judges coupon expiry at order.placed_on, not today, so the till matches what was promised at order time.

Coupons are evaluated with today=order.placed_on in quote_order. Check: a coupon expiring between placement and now still applies in amount_due (tests/test_workflow.py::test_amount_due_judges_expiry_at_placement).

## note (tallyho/workflow.py:Workflow.pay)

pay() still judges coupons by payment date, unlike amount_due; a coupon expiring between order and payment is rejected at pay.

pay() calls quote_order(order, self.coupons, today=on) with the payment date. Left unchanged because the request only asked for amount_due. Decide whether pay should also use placed_on so ledger and till agree.

## attempt

Real pytest suite could not run here: no pytest and no pip in the environment; new tests were only checked with a stand-in runner.

Run `pytest` in the repo root before merging. Four existing tests (test_models add/remove, test_store, test_report list cursor) failed only under the stand-in because it lacks their fixtures, so they are unverified, not known-bad.

## decision (tallyho/config.py:load_config)

messages read with raw=True so % in shop texts is not interpolated; keys stay lowercased by configparser

Check the [messages] block in load_config: parser.items("messages", raw=True). Keys come back lowercased because configparser's default optionxform is used; kept that to match the tax section. Verify with a file containing 'thanks = 100% off'.

## note (tests)

Test suite can't run here: pytest missing; unittest discover also errors on import

Before and after the messages change, `python3 -m unittest discover -s tests` gives 3 import errors (no pytest in /usr/bin/python3). Install pytest in a venv and run `pytest -q` to get real signal. No test covers load_config's [messages] section yet.

## decision (tallyho/models.py:Product)

cheaper_than raises CurrencyMismatch on differing currencies instead of comparing minor units.

Money is an order=True dataclass, so a plain < compares (minor, currency) and gives meaningless results across currencies. The check mirrors Money._check. See Product.cheaper_than and its test in tests/test_models.py.

## attempt (tests/test_models.py)

Could not run pytest: not installed, and pip is unavailable in this environment.

python3 here is /usr/bin/python3 with no pytest or pip module. The two new cheaper_than tests are unverified under pytest; I checked the same logic with an inline python3 -c script. Run `pytest` in an environment that has it to confirm.

## decision (tallyho/models.py:Order)

Order.heading uses the reviewer's format 'Order <id> of 2 Jan 2026', with fixed English month abbreviations, not ISO dates.

The `heading` property and `_MONTH_ABBR` tuple are in tallyho/models.py. The reviewer's test (tests/test_first_coupon_validity.py::test_1, not in this working copy) expects the day without a leading zero and an abbreviated month. The month table avoids locale-dependent strftime. Check by calling Order(...).heading with placed_on set; the unplaced case returns 'Order <id>'.

## note (tallyho/models.py:Order)

Test suite was not run here: pytest is missing and unittest discovery fails because tests/ is not a package.

Run `pytest` in an environment with it installed. Before the last change, 21 tests passed and the reviewer's single heading test failed. Only the heading format was changed afterwards, and the new output was checked by hand.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page and never follows next_cursor, so products() and orders() miss records past page one.

iter_records calls store.list_page once and never follows page.next_cursor, so collections over max_page_size (100 by default) are silently truncated. find_products in tallyho/repository.py pages through the cursor itself to avoid this. Left unfixed because it changes products() and orders(). To check: MemoryStore(max_page_size=2) with 5 products, then count what products() returns.

## decision (tallyho/repository.py)

find_products matches case- and accent-insensitively via NFKD + dropping combining marks + casefold, not slugify from text.py.

A reviewer's tests expect 'cafe' to match 'Café mug' and 'CAFÉ' to match 'Cafe table'. text.slugify drops all non-ASCII letters, so it cannot be used for this. The fold helper keeps non-Latin letters intact. Covered by test_find_products_ignores_case_and_accents in tests/test_repository.py.
