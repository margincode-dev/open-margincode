# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/models.py)

Instalments reuse Money.allocate, so earlier months absorb the remainder cents; an empty order gives `months` zero amounts.

I chose this over a custom split because allocate already sums exactly (tallyho/money.py, Money.allocate). Example: 10.00 over 3 gives 3.34, 3.33, 3.33. months < 1 raises ValidationError(field="months"). I did not run it or add tests.

## decision (tallyho/store/scan.py:iter_records)

iter_records now follows next_cursor across all pages; before, it read only the first page, so counts and last_id were wrong past page_size records.

Fixed in this change because last_id and count_records depend on it. Check: put 250 records in a MemoryStore, then count_records returns 250 and last_id returns the last id. No test file was added or run.

## note (tallyho/store/scan.py)

last_id scans the whole collection and returns the last record's id. It relies on list_page returning records in id order, as the RecordStore contract says.

The RecordStore interface has no way to seek to the end, so the scan is O(n). If a backend gains a reverse or tail listing, use it here. Ids are strings, so the order is lexicographic.

## decision (tallyho/pricing/quote.py)

line_discounts splits the whole subtotal-discounted amount pro rata by line subtotal, using largest remainder, so shares sum exactly to the discount.

Read _share_out in quote.py. The amount shared is subtotal - discounted, not the sum of coupon amounts, so a fixed coupon capped at zero is still fully allocated. Ties go to the earlier line. Check: shares sum to subtotal.minor - discounted.minor. Sample order (mug 2x12.50, book 20.00) with a 5.00 coupon gives 278 and 222 cents.

## note (tests/test_pricing.py)

The two new line_discounts tests have never been run: pytest is not installed and there is no venv. I only checked behaviour with an ad hoc python3 script.

Install pytest, then run `python3 -m pytest tests/test_pricing.py`. Both tests use the `order` fixture from tests/conftest.py. `python` is not on PATH here; use `python3`. Nothing is committed.

## note (tallyho/pricing/quote.py:Quote)

Packing slips don't print line_discounts yet. Quote.lines() and the CSV export in report/csv_export.py were left unchanged; only the data field was added.

Quote.line_discounts defaults to an empty list, so direct Quote(...) construction still works. quote_order is the only place that builds a Quote today (grep `Quote(`). Rendering it on the slip or in the CSV is still to do.

## decision (tallyho/pricing/coupons.py)

rename() overwrites any existing coupon already stored under the new code, the same as add() does. The request didn't say what a collision should do.

Look at CouponBook.rename. It pops the old key, then assigns _by_code[new.upper()], so a collision silently replaces the other coupon. If marketing wants a refusal or an error instead, check `new.upper() in self._by_code` before the assignment. Nothing tests this case.

## decision (tallyho/pricing/coupons.py)

rename() rebuilds the stored Coupon with dataclasses.replace(code=new) and strips whitespace from both codes. Changing only the dict key would leave the old name in discounts.

Coupon is a frozen dataclass. Coupon.discount() uses self.code for the discount name, and discounts_for() de-duplicates on c.code.upper(). Re-keying the dict alone would leave the old code showing up in both places. The lookup strips and upper-cases, so new is stripped before storing.

## note (tallyho/pricing/coupons.py)

rename() is untested. The suite was never run because the sandbox has no pytest, and no test was added. The only check was a manual python3 snippet.

The environment has `python3` but no `python` and no pytest, so tests/test_pricing.py (which uses CouponBook) was not run. The manual check covered rename 'save' to 'Spring' (case-insensitive), the old code returning None, and an unknown old code being a no-op. Install pytest, run the suite, and add rename tests, including the collision case.

## note (tests/test_money.py)

New test for Money.format_accounting was never run; pytest isn't installed in this environment and `python` is missing (only `python3`).

Only a manual `python3 -c` check was done (12.34 -> '12.34', -12.34 -> '(12.34)', 0 -> '0.00', -5 JPY -> '(5)'). Install pytest, then run `python3 -m pytest tests/test_money.py`.

## decision (tallyho/money.py)

Brackets are decided by `self.minor < 0`, with digits from `abs(self.amount)`. Zero is never bracketed. Decimal places follow the currency (JPY 0, KWD 3).

Deciding on `minor` keeps zero as '0.00', not '(0.00)'. The method is separate from `format()`, which still returns '12.34 USD' with the currency code. See the method in tallyho/money.py.

## decision (tallyho/validate.py)

The digit-rejection error message intentionally omits the customer's name, unlike check_sku/check_email/check_region, which echo the value.

A reviewer's test asserts the name string is not in str(ValidationError). My first version echoed it and failed. Don't add the value back to the message. Check with Customer('c1','R2D2','a@b.co'): field is 'name' and the name is absent from the message.

## note (tallyho/repository.py)

Customer now rejects empty or digit-containing names, so loading stored records with phone-number or code names will raise ValidationError.

repository.py:29 builds Customer straight from stored records and does not catch the error. Existing bad records will fail on load until they are cleaned up. I did not check or migrate the store data, and I added no tests to the repo. pytest isn't installed here, so I only checked by running a script.

## decision (tallyho/workflow.py:Workflow.place)

order.invoiced payload is {id, amount_minor, currency}. amount_minor is the Quote total in minor units. My first key name, 'total', failed the reviewer's test.

The task only said 'id and total'. A reviewer's test (not in the repo) fixed the key as 'amount_minor', next to a 'currency' key. Keep those names. The value is quote_order(...).total.minor, so it includes coupons and tax. Check by reading the publish call at the end of Workflow.place.

## decision (tallyho/workflow.py:Workflow.place)

place() now builds the quote before changing any state. If pricing fails, the order is not marked placed and nothing is published. order.invoiced comes after order.placed.

The quote is computed with quote_order(order, self.coupons, today=on) before order.placed_on is set and before _move(PLACED). pay() prices the same way, so the invoiced total should equal the later ledger sale unless coupons or tax change in between. No test in tests/ covers place() or the new event. I did not add one. I did not re-run the suite after the rename.

## attempt (tallyho/models.py)

SKU-only image name (sku.lower()+'.jpg') was wrong; the reviewer expects SKU plus name slug, e.g. mug-1-blue-mug.jpg.

The spec phrase 'what identifies the product' was read as the SKU alone, and the reviewer's test rejected that. The current code joins slugify(sku) and slugify(name). Check with Product('MUG-1','Blue mug',Money.of('1')).image_name.

## decision (tallyho/models.py)

Reuses tallyho.text.slugify for both parts and joins non-empty slugs with '-', so no leading or doubled dashes if a part slugifies to empty.

models.py imports slugify from .text, which does not import models, so there is no cycle. Behaviour of slugify (NFKD ascii folding, collapsed dashes) is in tallyho/text.py. The name is not unique, so the SKU stays in the file name.

## note (tests/test_models.py)

pytest was not installed and `python` was not on PATH in this environment, so the test suite was never run; only a manual python3 one-liner confirmed the output.

Run `python3 -m pytest tests/test_models.py` once pytest is available. test_image_name asserts mug-1-blue-mug.jpg for the conftest `mug` fixture.

## decision (tallyho/ledger.py)

Void memo is `void {order_id}`, not `void order {order_id}`. This differs from record_sale's `order {order_id}` memo, and a reviewer's test expects it.

My first version used `void order o1` and failed the reviewer's test_2 (tests/test_first_ledger_refund.py), which expects `void o1`. That test isn't in the repo. Keep the memo as `void {order_id}` in record_void unless that test is changed.

## note (tallyho/ledger.py)

record_void was never run here. The environment has no `python` and no pytest. It doesn't check that the sale exists and doesn't block voiding the same order twice.

record_void posts record_sale's legs with debits and credits swapped, using the same Quote. Nothing in the ledger links a void to its sale. If double-void protection is needed, it has to be added, probably by looking up memos or tracking order ids. Run the tests with an environment that has pytest.

## decision (tallyho/repository.py)

Customer ids are 'c' plus a 6-digit zero-padded number (c000001). The format came from the reviewer's tests, not from anything in the repo.

My first version returned unpadded 'c1', based on the 'c1' fixture in tests/conftest.py. A reviewer's test expected 'c000001', so I switched. The padded form also keeps string id order equal to numeric order, which the store's list_page uses. Unpadded ids such as 'c7' still count when finding the highest. Past c999999 the id gets longer and string ordering breaks. Check with tests/test_repository.py.

## note (tallyho/store/scan.py:iter_records)

iter_records used to read only the first page, so every scan was silently capped at 100 records. It now follows next_cursor.

The cap also hit Repository.orders(), Repository.products() and count_records. next_customer_id() depends on the fix, because with more than 100 customers it would otherwise reuse ids. tests/test_repository.py has a 250-customer test. pytest isn't installed in this environment, so I ran the tests by hand with python3.
