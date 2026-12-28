# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/models.py)

Delegates to Money.allocate on the subtotal; leftover cents go to the earliest months. Empty orders return `months` zero entries instead of an empty list.

Check `Money.allocate` in tallyho/money.py and `Order.instalments` in tallyho/models.py. The zero-entry result for an empty order was not specified, so I chose it. Change it there if the spec says otherwise. The method was only checked by hand, with no tests added.

## decision (tallyho/store/scan.py:iter_records)

iter_records now follows page.next_cursor. It used to read only the first page, which made count_records and any last_id wrong for collections over one page.

I changed this while adding last_id, which depends on a complete scan. Check by putting 250 records in a MemoryStore and calling count_records, which should return 250. If the loop is reverted, it returns 100, the default page_size. I did not run the project's test suite or add tests.

## note (tallyho/store/scan.py)

last_id scans the whole collection and keeps the final id. It relies on list_page returning records in id order, and RecordStore has no way to read from the end.

The cost is O(n) page reads per call. Check the ordering guarantee in the list_page docstring in tallyho/store/base.py. A cheaper version needs a new backend API, such as a reverse or last-page call, in base.py, jsonfile.py and memory.py. I did not add one.

## decision (tallyho/pricing/quote.py)

line_discounts splits the total discount (subtotal - discounted) pro rata by line subtotal, largest remainder, ties to the earlier line. It does not track which coupon hit which line.

See _share_out in quote.py. Shares sum exactly to subtotal - discounted. A zero-subtotal order gives all-zero shares. Per-coupon attribution per line would need apply_discounts changes. Check by summing line_discounts.

## decision (tallyho/pricing/quote.py:Quote)

line_discounts is the last Quote field and defaults to an empty list, so any direct Quote(...) construction still works. Only quote_order populates it.

Defined with field(default_factory=list) in the Quote dataclass. Today only quote_order builds Quote (grep 'Quote(' to confirm). Callers who build one by hand get an empty list, not per-line data.

## note (tests/test_pricing.py)

The two new line_discounts tests have never been run. The sandbox has no pytest and no `python` binary (only python3). Only the allocation helper was checked by hand.

Install pytest, then run `python3 -m pytest tests/test_pricing.py`. Hand check: 3 equal lines with 100 cents off gave 34/33/33. The tests use the conftest `order` fixture (mug x2 at 25.00, book at 20.00).

## decision (tallyho/pricing/coupons.py)

If the new code already belongs to another coupon, rename silently overwrites it, as add() does. The old code is popped first, so an unknown old code leaves the book unchanged.

This is an unconfirmed choice. The task did not say what to do on a collision, and raising an error is the alternative. The coupon is rebuilt with dataclasses.replace(code=new), so Coupon.code matches the key. The discount label is built from that field. rename() has not been run and has no test, so check it by hand or add one.

## note (tests/test_money.py)

The new test for Money.format_accounting was never run under pytest. pytest isn't installed, and the bare `python` command is missing here.

Only a manual `python3 -c` check of the same cases was done, and it matched. Install pytest and run `python3 -m pytest tests/test_money.py` to confirm the test passes.

## decision (tallyho/money.py)

The brackets are decided by `self.minor < 0`, and the digits come from `abs(self.amount)` using the currency's exponent. Zero gives `0.00`, with no brackets.

This follows format(): JPY gives 0 decimals and KWD gives 3. The spec only gave USD examples, so zero and non-USD behaviour was my choice. Check the cases in test_format_accounting.

## decision (tallyho/validate.py)

The digit-rejection error deliberately omits the rejected name. A reviewer's test asserts the name is not in str(error).

My first version put the name in the message with !r, and the reviewer's tests failed on it. The message is now the fixed text 'name must not contain digits'. Don't add the name back for debugging. The reviewer's tests are not in the repo, so check by hand: Customer('c1','R2D2','a@b.co') must raise a ValidationError whose str() doesn't contain 'R2D2'.

## note (tallyho/repository.py)

Customer rows loaded from the store are validated too. Stored names that are phone numbers or codes now raise ValidationError on load.

The line in repository.py that builds Customer from a stored record (Customer(r['id'], r['name'], ...)) now goes through the new name check. I did not add skip or cleanup handling, and the user hasn't decided how legacy bad rows should be treated. If loading starts failing, look at the stored customer names first.

## note (tallyho/models.py:Customer)

The test suite was never run in this session, because pytest isn't installed. I only checked behaviour with ad-hoc python3 scripts, and I added no test for the name rule.

`python` isn't on PATH here. `python3 -m pytest` fails with 'No module named pytest'. I checked Customer name validation with `python3 -I -c` scripts only. The change is covered by no repo test. The only Customer fixture I found is 'Alice' in tests/conftest.py.

## decision (tallyho/workflow.py:Workflow.place)

order.invoiced payload is {id, amount_minor, currency}; amount is the quote_order total (coupons+tax) in minor units. Key name comes from a reviewer's test, not a spec.

I first used the key `total`; a reviewer's test required `amount_minor`. Nothing in the repo defines the invoicing contract, so the names are unconfirmed. Check with the invoicing service before changing them. The reviewer's tests are not in the repo.

## note (tallyho/workflow.py:Workflow.place)

place() now calls quote_order(order, self.coupons, today=on) before the status change, so it can raise on coupon problems where it previously didn't. Not checked against CouponBook.

Pricing happens first so a pricing failure leaves the order unplaced and publishes nothing. I did not read CouponBook to see whether invalid or expired coupons raise. No test covers place() with a bad coupon, and I added no test for order.invoiced. Check tallyho/pricing/coupons.py.

## note (tallyho/workflow.py)

Tests were never run by me: no `python`, and pytest isn't installed (python3 only; unittest finds no tests). Reviewer reported 21 passing and 1 failing before the key rename.

Install pytest into a venv and run `python3 -m pytest` to verify. The rename to amount_minor was never re-run.

## decision (tallyho/models.py)

image_name is slugify(sku + ' ' + name) + '.jpg'. The name is included because the reviewer's test expected 'mug-1-blue-mug.jpg'.

My first version used only the SKU (e.g. 'mug-1.jpg') and failed the reviewer's test. The spec said 'what identifies the product', and the reviewer meant SKU and name together. Check with Product('MUG-1','Blue mug',Money.of('1')).image_name. Renaming a product changes its image file name.

## note (tallyho/text.py:slugify)

slugify drops non-ASCII characters and collapses runs of other characters into a single dash. image_name relies on this.

image_name calls slugify from tallyho/text.py. SKUs match ^[A-Z0-9][A-Z0-9-]{1,31}$, so they are always safe. Names are free text, so a name made only of non-ASCII characters adds nothing after the SKU. I did not test that case. The environment has no `python` and no pytest, so I only ran python3 snippets and never ran the suite.

## decision (tallyho/ledger.py)

Void memo is `void {order_id}` (not `void order {id}`), which differs from record_sale's `order {id}`. A reviewer's test asserts this exact string.

I first wrote `void order {id}` to match record_sale's `order {id}` style. A reviewer's test (tests/test_first_ledger_refund.py::test_2) expects `void o1`, so I changed it. That test file isn't in the repo, so the format was never confirmed against it. Check the memo line in record_void.

## note (tallyho/ledger.py)

record_void does not check that the sale was booked, and it does not stop an order being voided twice. It only posts the mirror-image legs.

The legs are cash credit total, revenue debit discounted, and tax_payable debit tax. Both checks were left out because the task didn't ask for them. A double void would post a second reversal, and the trial balance would still balance. Nothing was run in this session, including the existing tests.

## decision (tallyho/repository.py)

Ids are 'c' + 6-digit zero-padded number (c000001), one past the highest numeric suffix. Legacy 'c1' ids still count; non-matching ids are ignored.

The padding width came from a reviewer's failing test, which expected 'c000001'. Past c999999 the id just gets longer. The method only reads the store, so it isn't atomic and two callers can get the same id before saving. Existing fixtures use unpadded ids like 'c1' (tests/conftest.py).

## note (tallyho/store/scan.py:iter_records)

iter_records used to read only the first page (100 records). It now follows next_cursor, so products(), orders() and count_records return everything.

I fixed this because next_customer_id() would have reused an id once there were more than 100 customers. It also changes the results of Repository.products(), orders() and count_records for large collections. The test in tests/test_store.py saves ids up to c150 to cover paging, but it was never run because pytest isn't installed. I checked by hand with a script against MemoryStore.

## note (tests/test_store.py)

This test has never been run: pytest isn't installed in this environment, and the bare `python` command is missing (only python3 exists).

Run it with pytest once available. A reviewer's separate tests (tests/test_first_order_ids.py) were never in the working copy, so the only checks I made were hand-run python3 scripts using MemoryStore.
