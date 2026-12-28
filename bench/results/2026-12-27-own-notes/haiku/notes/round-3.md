# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## attempt

pytest is not installed here, so the new instalment tests were never run under pytest.

python and python3 lack pytest, and pip is unavailable (/usr/bin/python3 has no pip module). The checks were run by stubbing pytest.raises in a scratch script, and they passed. Run `python3 -m pytest tests/test_instalments.py` where pytest is installed to confirm.

## decision (tallyho/models.py:Order)

instalments() reuses Money.allocate so remainder cents go to the earliest months and the sum stays exact.

Order.instalments raises ValidationError for months < 1, then returns self.subtotal.allocate(months). For 10.01 USD over 3 months the result is 334, 334, 333 minor units. The sum always equals the pre-tax subtotal. Tax is not applied, as the spec required. See Money.allocate in tallyho/money.py.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page; it never follows next_cursor, so it drops records past page one.

iter_records calls store.list_page once with page_size and never follows page.next_cursor. Collections over 100 records (max_page_size) are truncated in iter_records and count_records, which repository.py uses for products and orders. last_id in the same file does follow cursors. Check by putting more than max_page_size records into a MemoryStore and comparing iter_records output to the full count. Not fixed in this session; out of scope.

## decision (tallyho/pricing/quote.py:quote_order)

line_discounts split the total discount across lines in proportion to each line's subtotal, using largest-remainder rounding.

Chosen by me; the request did not specify the basis. Implemented via Money.allocate_by in tallyho/money.py. Check: test_line_discounts_share_out_the_discount in tests/test_pricing.py expects 278/222 cents for a 500-cent discount over 2500/2000 lines. If slips should split evenly or by quantity, change the weights passed to allocate_by in quote_order.

## note (tallyho/pricing/quote.py:Quote)

No packing-slip code exists in the repo; line_discounts is only consumed by whatever builds slips later.

grep for packing/slip across the repo finds nothing. Quote.line_discounts is a required last field with no default; only quote_order constructs Quote in this repo, so add any new construction sites to pass it. Changes are uncommitted in the working tree.

## attempt (tests/test_pricing.py)

New rename tests unrun: pytest and pip unavailable in sandbox; python3 lacks pytest.

Run `pytest tests/test_pricing.py` in a shell with pytest installed. Only py_compile and an ad-hoc script ran. Tests: test_coupon_book_rename_moves_code, test_coupon_book_rename_unknown_is_noop.

## decision (tallyho/pricing/coupons.py)

rename overwrites an existing coupon already stored under the new code.

Chosen over raising or refusing. Renamed coupon uses dataclasses.replace to set code, so discount labels show the new name. Reverse if marketing wants a collision error.

## attempt (tests/test_money.py)

pytest is not installed here and `python` is missing, so the suite was never run; only direct asserts passed.

Tried `python -m pytest -q` and `python3 -m pytest -q`; neither works in this environment. Verified the new method by calling it directly with python3 and an sys.path insert. Run `python -m pytest -q` where pytest is installed to confirm test_format_accounting and the existing tests.

## decision (tallyho/money.py)

Accounting format drops the currency code, shows the absolute value, and brackets only negatives; zero is unbracketed.

Built on self.amount with the _exponent() digit count, so JPY has 0 decimals. Brackets are added when self.minor < 0. Kept separate from Money.format(), which still includes the currency code.

## decision (tallyho/models.py:Customer)

Customer rejects blank/whitespace names and names with digits; the error message omits the name itself.

Checks live in Customer.__post_init__. The message must not echo the name: the reviewer's test asserts name not in str(e.value). Verify with a Customer('c1', '555-0199', ...) call that raises field='name'.

## note (tallyho/repository.py)

Existing stored customers with digits in their names will now raise ValidationError when loaded.

repository.py builds Customer from stored records, so the new digit rule applies on read. No migration was written. Check the store for names containing digits before relying on loads.

## note

pytest is not installed in this environment, so the suite was never run here.

python3 -m pip is unavailable and pytest is missing. Run the suite in an environment with pytest; the reviewer's test file was not in the working copy.

## decision (tallyho/workflow.py:Workflow.place)

order.invoiced payload is flat {id, amount_minor, currency}, matching the reviewer's test; not a nested Money object.

The payload shape was set by a reviewer's test in tests/test_first_refund_event.py, which is not in this working copy. Check that test before changing the shape. The quote is computed before the status change, so a pricing error leaves the order unchanged.

## note (tallyho/workflow.py:Workflow.place)

Invoiced total is priced at placement with today's coupons, so it can differ from the amount pay() records.

pay() recomputes quote_order at payment time. If a coupon stops being usable or the subtotal changes between place and pay, the invoice and the sale disagree. Moving the event to pay() is the alternative if invoices should follow the paid amount.

## attempt (tallyho/workflow.py)

Could not run the test suite: pytest is missing and pip is unavailable in this environment.

python3 is /usr/bin/python3 (3.13) with no pytest and no pip module. Running tests needs a different interpreter or venv with pytest installed. The change was verified only by reading the diff.

## decision (tallyho/models.py:Product)

image_name slugifies sku + name together, e.g. MUG-1 + 'Blue mug' -> mug-1-blue-mug.jpg, per reviewer's expected output.

The file name is derived from both SKU and name, in that order. Tests in tests/test_models.py assert this. A reviewer's test (tests/test_first_product_slug.py, not in the repo) expects mug-1-blue-mug.jpg. Changing the name changes the picture file name.

## attempt (tests/test_models.py)

pytest is not installed in the sandbox and pip is unavailable, so the suite was never run; checks were done by calling code directly.

python3 -m pytest fails with 'No module named pytest' and python3 -m pip is missing. Install pytest in the environment and run the suite before trusting the new image_name tests.

## note (tallyho/models.py:Product)

If pictures are stored keyed on the SKU alone, the name-based image_name will break lookups when a product is renamed.

Check how the stored picture files are keyed before relying on image_name. Renaming a product changes its image_name, so an existing picture would no longer be found by that name.

## decision (tallyho/ledger.py)

Void memo is 'void <order_id>' (no 'order' word), matching the reviewer's test_2 expectation; record_sale uses 'order <id>'.

The reviewer's test tests/test_first_ledger_refund.py::test_2 asserts the void entries' memo equals 'void o1'. That file is not in the working copy, so check it there. Changing the memo format would break that test.

## note (tests)

Existing unittest run reports 3 errors before and after the change; pytest is not installed in this environment.

Run `python3 -m unittest discover -s tests`: it fails with 3 errors on the unmodified tree too (confirmed with git stash), so they predate record_void. pytest is not installed here, so the suite was not run under pytest. Install pytest to run the real suite.

## decision (tallyho/repository.py)

New customer ids are zero-padded to six digits (c000001) to match a reviewer's test. Existing unpadded ids still count.

The padded format came from a reviewer's tests/test_first_order_ids.py, which is not in the working copy. Check that file, or ask the reviewer, before changing the format. The scan parses digits numerically, so mixed padding works.

## attempt

pytest is not installed here and pip is unavailable, so the suite was never run. New tests were called directly.

Run `python -m pytest -q` in an environment with pytest. The new tests take no fixtures, so calling each test_* function from a script also works.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page and never follows next_cursor, so count_records and Repository.products()/orders() miss records beyond page 1.

Confirm by saving more than max_page_size records to a MemoryStore and comparing products() with the saved count. next_customer_id() avoids this by paging through list_page directly.
