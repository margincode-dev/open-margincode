# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## attempt (tests/test_models.py)

pytest unavailable here, so the new instalments tests were never run; only checked via a manual script.

The system python3 at /usr/bin/python3 has no pytest and no pip. The three tests added for Order.instalments (sum, remainder, months<1) are unverified. Run `pytest` in the project root to confirm them.

## decision (tallyho/models.py)

Splits subtotal via Money.allocate; validates months with require_positive, so the error field is 'months'.

Remainder cents go to the first months (no month differs by more than one cent). Nothing is committed; the change is in the working tree on main. Reuse of require_positive and allocate is deliberate, not a new validator.

## attempt (tests/test_store.py)

pytest is not installed here and pip is missing; test_last_id has not run under pytest, only a standalone check.

Run `python3 -m pytest tests/test_store.py` in an environment with pytest. The standalone check at /tmp/lastid-check/check.py covers the same assertions for both backends and passed.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page and ignores next_cursor, so collections over max_page_size are truncated.

Compare with last_id, which follows next_cursor. Repository callers in tallyho/repository.py rely on iter_records, so products and orders beyond one page are silently dropped. Not fixed; check with a collection of more than 100 records.

## decision (tallyho/pricing/quote.py)

line_discounts splits the discount proportionally to line subtotals, largest-remainder rounding, not evenly.

Quote.line_discounts is filled by quote_order via _share_out, which divides total off by each line's subtotal minor units, floors, then gives leftover minor units to largest fractional remainders (earlier line first on ties). Check tests/test_pricing.py for the 10% example (250/200) and the 4/3/3 rounding case.

## note (tallyho/pricing/quote.py:Quote)

Quote.line_discounts has no default; only quote_order constructs Quote, so any new Quote call must pass it.

The field sits last in the frozen dataclass with no default. grep for 'Quote(' shows only quote_order. Packing-slip rendering that uses line_discounts does not exist yet; Quote.lines() was left unchanged.

## attempt (tests/test_pricing.py)

pytest is not installed in this environment and pip is unavailable, so the new tests were never run under pytest.

Attempted python3 -m pytest and pip install pytest; both failed (no module, no pip). The new assertions were checked with an ad hoc script that passed. Run python -m pytest -q in an environment with pytest to confirm the two new tests.

## decision (tallyho/pricing/coupons.py)

rename overwrites any coupon already stored under the new code, matching add(); it does not refuse or raise.

Chosen by default, not requested. If a shop has both OLD and NEW coupons, renaming OLD to NEW silently replaces NEW. Check the behaviour and decide whether to guard it. Tests in tests/test_pricing.py cover only the non-colliding cases.

## note (tallyho/pricing/coupons.py:CouponBook.add)

add() does not strip the code, but get() does, so a padded code passed to add() can never be looked up.

add() keys by coupon.code.upper() with no strip, while get() strips its argument. rename() now strips the new code (fixing a reviewer failure), but add() was left unchanged as out of scope. Verify by adding Coupon(' x ', ...) and calling get('x').

## attempt (tests/test_pricing.py)

pytest is not installed in this environment, so the new rename tests were run by calling them directly with python3.

python and pytest were missing here. Running python3 -m pytest fails with 'No module named pytest'. The two rename tests passed when called directly via python3 -c. The full suite was not run. Rerun with pytest installed.

## note (tallyho/money.py)

format_accounting returns unsigned text in brackets for negatives, with no currency code, using the currency's minor-unit exponent.

Added to tallyho/money.py beside format(). Tests in tests/test_money.py::test_format_accounting cover USD, zero, JPY (0 exponent) and KWD (3 exponent). Check with the test suite.

## attempt (tests)

The bare python command is missing here; python3 lacks pytest, so tests ran in a temp venv.

Running pytest needs a venv: python3 -m venv /tmp/<name>, then pip install pytest and -e . inside it, then python -m pytest -q. Expect 22 passing.

## decision (tallyho/models.py:Customer)

Error messages for bad customer names omit the name itself, since names are personal data.

Customer.__post_init__ raises ValidationError(field='name') for empty/whitespace or digit-containing names. Messages are fixed strings with no f-string of self.name. A reviewer test asserts the raw name is not in str(error). Check: tests/test_first_customer_region.py (not in this working copy) and the Customer.__post_init__ body.

## note (tests/test_models.py)

Pytest is not installed in this environment; new Customer name tests were not run under pytest.

Only verified by calling Customer directly via PYTHONPATH=. python3. Run pytest in an env with it installed to confirm the parametrized test and the full suite.

## decision (tallyho/workflow.py:Workflow.place)

order.invoiced payload is {id, amount_minor, currency}, chosen to match the reviewer's test.

First tried {id, total: str amount}; the reviewer's test in tests/test_first_refund_event.py::test_1 expects amount_minor and currency instead. That test is not in this working copy. Check it against the current payload before changing either side.

## attempt (tallyho/workflow.py:Workflow.place)

String-formatted total payload was rejected by the reviewer's test; dead end.

Using str(q.total.amount) as 'total' failed test_1 with a dict mismatch. Do not revert to that shape without confirming with the reviewer's test.

## note (tallyho/workflow.py:Workflow.place)

Tests were not run locally: pytest is missing here, and only py_compile was checked.

Run the full suite (pytest) in an environment with pytest installed. The reviewer reported 21 passed and 1 failed before the payload fix, and the fix itself is unverified.

## decision (tallyho/models.py:Product)

image_name is slugify(sku + name) + '.jpg', not SKU alone; reviewer expects 'mug-1-blue-mug.jpg' for MUG-1 'Blue mug'.

See the image_name property in Product and test_image_name_from_sku_and_name in tests/test_models.py. Check: Product('MUG-1','Blue mug',Money.of('1')).image_name == 'mug-1-blue-mug.jpg'. The reviewer's tests are not in the working copy.

## attempt (tests/test_models.py)

pytest and pip are not available in this sandbox; the test suite was never run, only checked by hand.

python3 has no pytest and no pip module (/usr/bin/python3). Run `pytest` in a real environment before trusting the new tests test_image_name_from_sku_and_name and test_image_name_is_read_only.

## decision (tallyho/ledger.py)

Void memo is 'void <order_id>', not 'void order <order_id>', to match a reviewer test. record_sale uses 'order <id>'.

The reviewer's tests/test_first_ledger_refund.py::test_2 expects memo 'void o1'. Their file is not in the working copy, so check it before changing the memo format. tests/test_ledger.py asserts the same string.

## note

pytest is not installed here, and 'python' is missing. Run the new tests by calling the functions directly.

Only python3 exists, and it has no pytest. The two tests take no fixtures, so this works: PYTHONPATH=. python3 -c "import sys; sys.path.insert(0,'tests'); import test_ledger as t; t.test_record_void_reverses_sale(); t.test_record_void_is_booked_on_its_own_date_with_memo()". The full suite has not been run.

## decision (tallyho/repository.py)

Customer ids are "c" + six zero-padded digits ("c000001"), chosen to match a reviewer's test, not an existing repo convention.

The repo has no id-format convention; tests/conftest.py only uses "c1" as a fixture value. The six-digit width came from a reviewer's failing test (tests/test_first_order_ids.py, not in this copy) expecting "c000001" on an empty store. Existing unpadded ids like "c4" still count toward the max. Check with the reviewer or the caller of next_customer_id before changing the width.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page of a collection; next_customer_id pages with list_page directly for this reason.

iter_records calls store.list_page once and never follows next_cursor, so any whole-collection scan through it silently stops at max_page_size records (100 by default). I did not fix it because it is outside this task. Repository.next_customer_id in tallyho/repository.py walks all pages itself. Verify with a store holding more than one page of records.

## note

Tests need a venv with pytest: system python3 lacks it and bare `python` is absent here.

Run with a venv that has pytest installed, e.g. `python3 -m venv /tmp/tallyho-venv && /tmp/tallyho-venv/bin/pip install pytest`, then `/tmp/tallyho-venv/bin/python -m pytest -q`. The last run passed 27 tests. next_customer_id is not atomic, so concurrent callers can receive the same id; that is not handled.
