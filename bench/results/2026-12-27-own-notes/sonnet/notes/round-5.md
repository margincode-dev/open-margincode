# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## note (tallyho/models.py)

Order.instalments was never run: no `python` on PATH, python3 lacks pytest, no uv. Its two new tests in tests/test_models.py have not been executed.

Install pytest or find the project's venv, then run `python3 -m pytest tests/test_models.py`. The new tests are test_instalments_sum_to_subtotal and test_instalments_rejects_bad_months.

## decision (tallyho/models.py)

Instalments delegate to Money.allocate on the pre-tax subtotal. Remainder cents go to the earliest months. Non-int or <1 months raises ValidationError(field='months').

Tax is not included because the request asked for the amount before tax. The remainder rule comes from Money.allocate in tallyho/money.py, which divmods and gives one extra minor unit to the first `rest` parts. Changing the distribution means changing allocate, which other code may use.

## decision (tallyho/store/scan.py:iter_records)

iter_records now follows next_cursor across all pages; it used to read only the first page, which also made count_records undercount.

That fix was outside the requested last_id change but last_id depended on it. Check by putting 250 records in a MemoryStore: count_records should return 250 and last_id the highest id. No regression test was added.

## decision (tallyho/store/scan.py)

last_id returns the final record id seen while iterating, with no max() comparison, because list_page documents id order.

If a backend ever returns records out of id order, last_id will be wrong. RecordStore.list_page in tallyho/store/base.py states the id-order contract. Check it by reading that docstring and the MemoryStore and JsonFileStore list_page implementations.

## note (tallyho/store/scan.py)

No tests were run: python is not on PATH here (use python3) and pytest is not installed. Verification was a manual MemoryStore script.

The existing suite has not been run against the iter_records change. Install pytest and run it before relying on the pagination fix.

## decision (tallyho/pricing/quote.py)

line_discounts splits the whole subtotal-discounted amount pro rata by line subtotal, with largest-remainder rounding so shares sum exactly.

Ties go to the earlier line. A zero subtotal gives all zeros. The split uses line subtotals, not taxable share, so it is independent of tax. To check, call quote_order with a fixed coupon on a multi-line order and confirm sum(line_discounts) == subtotal - discounted.

## note (tallyho/pricing/quote.py:Quote)

line_discounts has a default_factory=list so direct Quote(...) construction still works. Quote.lines() was not changed and does not print per-line amounts.

Packing-slip rendering is not done; only the data exists. The new tests in tests/test_pricing.py have never been run, because pytest is not installed in this environment (python3 -m pytest fails). The logic was checked only with an ad hoc script.

## decision (tallyho/pricing/coupons.py)

If the new code already belongs to another coupon, rename silently replaces it, as add() does. It does not raise an error.

Not covered by the task spec. I chose to match add() semantics. If marketing wants a collision error instead, change rename(): check self._by_code for new.upper() before the assignment, ignoring the case where it is the same coupon being renamed.

## note (tallyho/pricing/coupons.py)

rename() has no tests, and the existing suite was not run. I only checked it with an ad-hoc python3 script (the sandbox has no `python`).

The ad-hoc check covered: rename found under the new code and gone from the old, unknown code a no-op, and a case-only rename (B to b) keeping the new casing. Add real tests and run the suite.

## note (tests/test_money.py)

New test for format_accounting was never run: pytest isn't installed for python3 here and there is no `python` binary.

Only a manual python3 -c check was run. It gave 12.34, (12.34), (5) for -5 JPY, and 0.00 for zero. Install pytest, then run `python3 -m pytest tests/test_money.py` to confirm the test passes.

## decision (tallyho/money.py)

Brackets are decided by `self.minor < 0`, and the text is built from abs(amount), so zero is never bracketed. Decimals follow the currency exponent.

The method calls _exponent(currency), so unknown currencies raise ValidationError, as format() does. It has no currency code and no thousands separators. Check the method itself in tallyho/money.py, next to format().

## note (tallyho/models.py:Customer.__post_init__)

Customer rejects empty, whitespace-only or digit-containing names. Test suite not run (no pytest here) and no test added; only hand-checked.

The name check is in Customer.__post_init__, with no test added. pytest isn't installed in this environment (python3 -m pytest fails), so the suite was never run. I checked by hand: '', '  ', '555-1234' and 'Bob2' raise ValidationError with field='name'; 'Ann' passes. To check, install pytest and run tests/test_models.py, then add Customer name cases.

## note (tallyho/models.py:Customer)

Stored customers with numeric names now fail validation when loaded into Customer. The store load path was not inspected, so the impact is unknown.

The new rule makes existing stored customers with phone-number or code names raise ValidationError if they are rebuilt as Customer. I did not read tallyho/store/*.py or the code that loads records, so I don't know whether that load path builds Customer or how it handles the error. Check that before relying on the stored data.

## decision (tallyho/workflow.py:Workflow.place)

order.invoiced payload uses key `amount_minor` (int minor units) plus `currency`, not `total`. A reviewer's test requires that name. The invoicing consumer is unverified.

I first used `total` because the request said "its total". A reviewer's test then failed and expected `{id, amount_minor, currency}`, so I renamed it. If the invoicing service reads `total`, one side needs to change. The test file `tests/test_first_refund_event.py` is not in this repo. Check the payload with `Workflow(Ledger()).place(order, date)` and read `bus.history`.

## note (tallyho/workflow.py:Workflow.place)

`place` quotes with `quote_order` before changing state. A pricing error leaves the order DRAFT. The invoiced total can differ from the later `pay` total if coupons or tax change.

The `order.invoiced` event is published after `order.placed`, via `self.bus.publish`. The total comes from `quote_order(order, self.coupons, today=on).total`, so it includes discounts and tax. `pay()` quotes again at payment time. Nothing reconciles the two. The reviewer's test called `quote_order(o, today=...)` without a coupon book, so coupon handling is untested.

## note (tallyho/workflow.py)

My change was never run against the repo's pytest suite, because pytest isn't installed in this environment. I only ran a manual smoke script.

`python` is missing and `python3` has no pytest. Only a hand-built Order smoke script ran, and it showed both events in `bus.history`. The reviewer reported 21 existing tests passing and one failing. That failure was the key name, which I have since renamed but not re-run.

## decision (tallyho/models.py)

image_name uses slugify(sku + ' ' + name) + '.jpg'. A SKU-only name was tried first and rejected: a reviewer's test expected the name to be part of the file name.

See the property in tallyho/models.py. The first version used only the SKU and gave 'mug-1.jpg'. The reviewer expects 'mug-1-blue-mug.jpg' for Product('MUG-1','Blue mug'). I assumed the spec's 'what identifies the product' means SKU plus name. Renaming a product changes its image file name.

## note (tests/test_models.py)

Nothing was run under pytest: the environment has `python3` but no `python` and no pytest. Only a manual python3 check of the one example was done.

The test was updated to expect 'mug-1-blue-mug.jpg'. Install pytest, or use another environment, and run the full suite to confirm. The reviewer's own tests (tests/test_first_product_slug.py) were never in the working copy.

## decision (tallyho/ledger.py)

Void memo must be exactly `void <order_id>`, not `void order <id>`; a reviewer's test asserts this. It differs from record_sale's `order <id>` memo on purpose.

The first version used `void order {id}` and failed a reviewer test (tests/test_first_ledger_refund.py::test_2, not in the repo) expecting `void o1`. Fixed in record_void. Not verified locally: pytest isn't installed.

## note (tallyho/ledger.py)

record_void mirrors record_sale (swaps debits and credits) and has no guard against a missing sale or a double void.

It trusts the caller to pass the same quote used for the sale. Add checks by scanning self.entries for the `order <id>` memo. No test for it was added here.

## decision (tallyho/repository.py)

Customer ids are 'c' + 6-digit zero-padded number (c000001). The format comes from a reviewer's test, not from anything in the repo.

I first guessed 'c<N>' and the reviewer's test expected 'c000001'. The scan parses legacy unpadded ids (c1, c10) by number, so they still count. Anything else (e.g. 'legacy') is ignored. The method does not reserve the id, so two callers can get the same one. See tests/test_repository.py.

## note (tallyho/store/scan.py:iter_records)

iter_records used to read only the first page. I changed it to follow next_cursor, which also changes products(), orders() and count_records.

Before the fix, collections of more than 100 records were silently truncated. Check with a MemoryStore(max_page_size=2) holding 5 records. tests/test_store.py has test_iter_records_follows_pages. pytest isn't installed in this environment, so I only ran the new checks by hand and never ran the full suite.
