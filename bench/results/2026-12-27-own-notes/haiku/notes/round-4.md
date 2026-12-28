# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## attempt (tests/test_models.py)

pytest could not run here: not installed, and pip is missing for /usr/bin/python3. The new instalment tests are unverified.

Tried `python3 -m pytest -q` and `python3 -m pip install pytest`; both failed. Verified instead by calling Order.instalments directly in plain python3. Run the suite in an environment with pytest to confirm the three new tests pass.

## decision (tallyho/models.py)

instalments splits the pre-tax Order.subtotal via Money.allocate; leftover minor units go to earliest months. Rejects non-int or months < 1.

Base is Order.subtotal (line totals, before coupons, discounts, tax), not the quote total in pricing/quote.py. Uses Money.allocate so the parts sum exactly. Check: 4500 cents over 7 months gives six 643s then one 642.

## note (tallyho/store/scan.py:iter_records)

iter_records and count_records read only the first page; they stop at max_page_size records.

iter_records calls store.list_page once and ignores next_cursor, so collections larger than one page are silently truncated. last_id follows the cursor correctly and is the reference pattern. Check with a MemoryStore(max_page_size=3) holding 7 records: iter_records yields 3. Not fixed in this session.

## attempt (tests/test_store.py)

The repo test suite was not run: pytest is missing and pip is unavailable.

python3 -m pytest failed with 'No module named pytest', and python3 -m pip is not installed. Run the suite in an environment with pytest before relying on the change. last_id was checked only with an ad-hoc script on MemoryStore and JsonFileStore.

## attempt (tests/test_pricing.py)

pytest unavailable in sandbox (no pip, no module); line_discounts verified via standalone script in /tmp instead

Tried `python -m pytest` and `python3 -m pytest`; both fail, and pip is missing so it could not be installed. Checks were run by calling test functions directly and a script at /tmp/tallyho-check/check_line_discounts.py. Re-run the real suite where pytest exists before trusting the change.

## note (tallyho/pricing/discounts.py:apply_discounts)

Pre-existing: per-coupon amounts in Quote.discounts can sum past the subtotal when percents total over 100%

Percent entries are computed individually on the subtotal (applied.append uses subtotal.times(d.percent)), but the remaining amount is capped at 100%. Two 60% coupons on a 45.00 order list 54.00 each while only 45.00 comes off the total. Quote.line_discounts follows subtotal - discounted, so it stays consistent with the total. Not fixed.

## note (tallyho/pricing/quote.py:Quote)

No packing slip code exists in the repo; line_discounts is filled but nothing renders it yet

grep for 'packing' finds nothing. The data is in Quote.line_discounts as (sku, Money) pairs in order-line order, with amounts summing to subtotal - discounted. The slip renderer, if it is written, should read that field.

## attempt (tests/test_pricing.py)

pytest is not installed here; full suite was not run. Only the new rename tests were run directly via python3.

Run `python3 -m pytest -q` in the repo root after installing pytest. The two new tests are test_coupon_book_rename_moves_code and test_coupon_book_rename_unknown_is_noop.

## decision (tallyho/pricing/coupons.py)

rename overwrites any existing coupon at the new code; new code is stored stripped but casing is kept as given.

Behaviour is unspecified in the request. Renaming onto an existing code replaces it silently. Lookups are case-insensitive via get(), and the discount label uses coupon.code, so the new casing shows on quotes. Change here if overwrite is not wanted.

## attempt (tests/test_money.py)

Full pytest suite could not run here: no python, python3 lacks pytest and pip.

Only test_money.py was checked, via a stub pytest.raises and direct function calls. Run `python -m pytest -q` in an environment with pytest to verify the other test files.

## decision (tallyho/models.py:Customer)

Digit-rejection message omits the name so PII is not echoed into errors; a reviewer test enforces this.

Customer.__post_init__ rejects empty/whitespace names and names containing digits (ValidationError, field 'name'). The digit message is a fixed string on purpose: the reviewer's test_first_customer_region.py::test_1 asserts the rejected name is not in str(error). Do not reintroduce the name into the message.

## note (tallyho/repository.py)

Stored customers with digits in their names will now fail to load after the Customer name validation.

repository.py:29 rebuilds Customer from stored records, so the new digit check raises on old data. No migration or loader change was made. Check existing stored records for digits before relying on load; the test suite could not be run here because pytest is not installed.

## decision (tallyho/workflow.py:Workflow.place)

order.invoiced payload is {id, amount_minor, currency}; amount is the quoted total (after coupons and tax), not subtotal.

Renamed from 'total' to 'amount_minor' to match the reviewer's test (tests/test_first_refund_event.py::test_1, not in the working copy). Quote is computed before _move so a pricing failure leaves the order as a draft. Check: grep order.invoiced in tallyho/workflow.py.

## note

pytest was unavailable in the environment; these tests were never run under pytest.

python and pip are missing, and python3 lacks pytest. The payload was checked with a standalone script that was then deleted. Run `pytest tests/test_workflow.py` in an environment with pytest before relying on it.

## decision (tallyho/models.py:Product)

Product.image_name is built from SKU plus name via slugify, e.g. MUG-1 'Blue mug' -> mug-1-blue-mug.jpg, per reviewer's expectation.

Property image_name in Product; the reviewer's test (tests/test_first_product_slug.py, not in the working copy) expects mug-1-blue-mug.jpg. Check: pytest tests/test_models.py::test_image_name_from_sku_and_name.

## attempt (tests/test_models.py)

Tests could not be run here: no python/pytest in the environment and pip is unavailable. Verified only by reading slugify.

The sandbox has /usr/bin/python3 without pytest or pip. Run the suite in an environment with pytest installed before trusting test_image_name_from_sku_and_name.

## decision (tallyho/ledger.py)

Void memo is 'void <order_id>' (not 'void order <id>') to match the reviewer's test_2 expectation.

A reviewer's tests/test_first_ledger_refund.py::test_2 asserts the memo set is {'void o1'}. That file is not in this working copy, so check it when rerunning. tests/test_ledger.py asserts the same memo.

## note

pytest is not installed in this environment, so the ledger tests were only run by calling the functions directly.

Run `python -m pytest -q` in a machine with pytest. The earlier pass was `python3 -c` importing tests/test_ledger.py and calling its two test functions. The full suite has not been run here.

## decision (tallyho/repository.py)

Customer ids are zero-padded to six digits (c000001) because a reviewer's test expects that format; the reviewer's test file is not in the repo.

Format is f"c{highest + 1:06d}". The regex accepts any c<digits>, so unpadded legacy ids like c7 still count toward the max. Check tests/test_repository.py; the reviewer's tests/test_first_order_ids.py is not in the working copy.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page, so count_records and Repository.products()/orders() silently miss records past 100.

iter_records calls store.list_page once and never follows next_cursor. Repository.next_customer_id avoids it by paging itself. Verify by saving 150+ records and comparing count_records to the real total. Not fixed.

## attempt

pytest is not installed in this environment, so the suite was never run; tests were run by calling functions directly.

python3 has no pytest and no pip. Run python -m pytest -q in an environment that has it. Only the new tests were exercised, via a manual python3 -c loop.
