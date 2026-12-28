# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## attempt (tests/test_models.py)

New instalments tests never ran: pytest is not installed here and pip is unavailable.

python3 lacks pytest and pip, and python is not on PATH. Run `python3 -m pytest tests/test_models.py` in an environment that has pytest. The behaviour was only checked with an ad-hoc script: 4500 cents over 3 gives [1500]*3, and over 7 gives [643]*6+[642].

## decision (tallyho/models.py:Order)

instalments() splits via Money.allocate, so leftover minor units go to the earliest months and the amounts sum exactly to subtotal.

See Order.instalments and the Money.allocate docstring in tallyho/money.py. It validates months itself with field='months', so the error names the argument, not allocate's 'parts'. Changing the rounding means changing allocate's behaviour, which other callers may depend on.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page and never follows next_cursor, so large collections are truncated.

It calls store.list_page once and yields from that page only. repository.py uses it for products and orders. Check by comparing its output with a MemoryStore(max_page_size=3) holding more than three records. Left unfixed because it was outside the last_id request.

## decision (tallyho/store/scan.py)

last_id walks the cursor to the final page instead of reusing iter_records, to avoid the first-page truncation.

It loops list_page with store.max_page_size and returns the last record's id, or None if empty. Reusing iter_records would return the wrong max on multi-page collections.

## attempt (tests/)

Test suite could not run: pytest is not installed, and unittest errors on the pytest-style tests.

Run with python3 -m pytest after installing pytest. Running PYTHONPATH=$PWD python3 -m unittest discover -s tests fails with 3 errors because of the pytest fixtures and conftest. last_id has no test yet; tests/test_store.py is the place to add one.

## decision (tallyho/pricing/quote.py)

Line discounts split proportionally via cumulative floor division so parts sum exactly to subtotal - discounted.

Chosen over Money.allocate, which splits evenly and ignores line subtotals. Each part is the difference of consecutive floored running totals. Verify with tests/test_pricing.py::test_line_discounts_rounding_is_exact.

## attempt (tests/test_pricing.py)

pytest is not installed here and pip is unavailable, so the suite could not run.

python3 is /usr/bin/python3.13 with no pytest or pip. I checked the pricing tests with a stand-in runner at /tmp/tallyho-runner/run.py, which rebuilds the fixtures by hand. Run python -m pytest -q in an environment that has pytest to confirm the full suite.

## note (tallyho/pricing/quote.py:Quote)

No packing slip renderer exists yet, so Quote.line_discounts is not displayed anywhere.

A grep for packing or slip finds only a comment in quote.py. The packing slip output still needs to be built and should read Quote.line_discounts. The changes are uncommitted in the working tree.

## note (tests/test_pricing.py)

pytest is not installed here; new rename tests were only run by calling them directly.

Python here is /usr/bin/python3 without pytest, and `python` is absent. Run `python3 -m pytest tests/test_pricing.py` once pytest is available to confirm the full pricing suite, including the two new rename tests and the existing coupon tests, still passes.

## decision (tallyho/pricing/coupons.py)

Rename onto an existing code overwrites that coupon; new code is stored trimmed.

rename pops the old key, then calls add with dataclasses.replace(coupon, code=new.strip()). If a coupon already exists under the new code, it is silently replaced, matching add(). The spec did not say what to do in this case. Revisit if marketing needs a collision error instead.

## attempt (tests/test_money.py)

pytest is not installed here and pip is missing, so the suite was never run; only stdlib asserts were checked.

Run `python -m pytest -q` in an environment with pytest to confirm the full suite. The new test asserts 12.34 -> "12.34", -12.34 -> "(12.34)", 0 -> "0.00", JPY -1 -> "(1)", KWD -1.5 -> "(1.500)". The same assertions passed via `python3 -c` with sys.path set to the repo root.

## decision (tallyho/models.py:Customer)

Error message omits the rejected name; a reviewer test requires it not appear in str(ValidationError).

Customer.__post_init__ raises 'name must not contain digits' without echoing self.name. Reviewer test tests/test_first_customer_region.py::test_1 asserts name not in str(e.value). Keep messages free of the raw name (names may be personal data).

## attempt (tests/test_models.py)

Could not run pytest: no pytest, pip, or python binary in this environment; only stdlib python3.

python/pip missing on PATH and /usr/bin/python3 has no pytest or pip. Verified Customer logic with a stdlib python3 -c script instead. Run the full pytest suite before merging.

## note (tallyho/repository.py)

Stored customers with digit or blank names will now fail to load; no migration was added.

repository.py:29 rebuilds Customer from stored records, so the new name validation applies on read. Check the store for existing bad names before deploying; a cleanup or migration may be needed.

## decision (tallyho/workflow.py:Workflow.place)

order.invoiced is published after order.placed, only on success; payload is {id, amount_minor, currency}.

Total comes from quote_order(order, self.coupons, today=on).total, the same pricing as pay(). amount_minor and currency are used because Money is not JSON-serializable. The key name amount_minor is required by the reviewer's test tests/test_first_refund_event.py::test_1, which is not in the working copy. Check with: python3 -I /tmp/smoke/check_invoiced.py (scratch script, outside the repo).

## attempt (tests)

Could not run pytest: not installed, and neither pip nor python3 -m pip is available here.

Running python3 -m pytest and python3 -m unittest discover both fail on the missing pytest module. Confirm the suite (21 passing per reviewer) in an environment that has pytest before relying on the change.

## decision (tallyho/models.py:Product)

image_name is built from sku + name (slugified), not sku alone, because the reviewer's test expects mug-1-blue-mug.jpg.

The reviewer's test tests/test_first_product_slug.py is not in this working copy. It asserts Product('MUG-1', 'Blue mug', ...).image_name == 'mug-1-blue-mug.jpg'. To check, rerun that test against the current code.

## attempt (tallyho/models.py:Product)

A SKU-only image_name (mug-1.jpg) failed the reviewer's test; that version was replaced.

The first version returned slugify(self.sku) + '.jpg'. It was replaced by slugify of sku and name, so do not revert to SKU-only.

## note (tallyho/models.py:Product)

No pytest or pip in this environment, and no unit test for image_name exists in tests/.

Only python3 is available, with no pytest, so the test suite was not run here. Add a test to tests/test_models.py, or run pytest in an environment that has it installed.

## decision (tallyho/ledger.py)

Void memo is 'void <order_id>', not 'void order <order_id>', to match the reviewer's test expectation.

The reviewer's test (tests/test_first_ledger_refund.py, not in this working copy) asserts the void memo is exactly 'void o1'. record_sale still uses 'order <id>', so the two memos are asymmetric on purpose. Check: grep the memo strings in ledger.py and the reviewer's test.

## note (tallyho/ledger.py)

record_void does not guard against voiding the same order twice; the ledger doesn't track booked orders.

Calling record_void twice for one order posts the reversal twice and drives balances negative. Ledger has no order index, so a guard would need order tracking added to Ledger. Not yet addressed or requested.

## note (tallyho/ledger.py)

Repo test suite was not run: pytest is missing here, and the reviewer's failing test file isn't in the repo.

Verified only by hand-run python snippets (sale+void nets to zero; void memo is 'void o1'). Run `python -m pytest` in an env with pytest installed to confirm the full suite, including the reviewer's test_first_ledger_refund.py.

## decision (tallyho/repository.py)

Customer ids are c + six-digit zero-padded number, one past the highest numeric id; the reviewer's test expects c000001.

Ids are parsed with _CUSTOMER_ID (c(\d+)) and non-matching ids are ignored. Padding was set after a reviewer test failed on 'c1'. Check with the reviewer's tests/test_first_order_ids.py, which is not in this working copy.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page, so products(), orders() and count_records miss records past max_page_size.

It calls list_page once and never follows next_cursor. next_customer_id avoids it by paging with the cursor itself. Fixing it would change behaviour in Repository.products/orders. Reproduce with MemoryStore(max_page_size=2) and more than 2 records.

## attempt

pytest is not installed and pip is unavailable here, so the new tests were only checked with plain Python.

Running python3 -m pytest failed with 'No module named pytest'. The same assertions were run via python3 -I against the repo path. Run python -m pytest -q on a machine with pytest before relying on the tests.
