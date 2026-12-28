# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/models.py)

instalments() delegates to Money.allocate, so leftover cents go on the earliest months. An empty order returns `months` zero amounts instead of raising.

The request didn't say how to handle remainders or empty orders. I used Money.allocate (tallyho/money.py) for an exact sum with the extra minor units on the first instalments, e.g. 10.00 over 3 months gives 3.34, 3.33, 3.33. An empty order has a zero subtotal, so it returns zero Money values. Tax is not included. Check by calling Order.instalments on a small order.

## note (tests/test_models.py)

The three new instalments tests have never been run. pytest isn't installed in this environment, and there is no venv.

`python`, `pytest` and `python3 -m pytest` all failed here (only python3 exists, with no pytest). I checked the method by hand with python3 instead: the 3-month split, months=1 returning [subtotal], and months of 0 and -1 raising ValidationError. Install pytest and run tests/test_models.py before relying on the new tests.

## decision (tallyho/store/scan.py:iter_records)

iter_records now follows page.next_cursor. It used to read only the first page, which capped count_records and last_id at 100 records. This goes beyond the requested last_id.

last_id is built on iter_records, so the pagination fix was needed for it to be right on large collections. Check: put 250 records in a MemoryStore. last_id should return the 250th id and count_records should return 250.

## note (tallyho/store/scan.py)

last_id scans every page to find the last record, so it costs O(n). It relies on list_page returning records in id order, as the RecordStore docstring promises. It has no test.

I ran it by hand against MemoryStore only, not JsonFileStore. pytest isn't installed here, so the suite was never run. If a backend can seek to the end of a collection, a faster last_id would be possible. Ids are strings, so 'highest' means string order.

## decision (tallyho/pricing/quote.py)

line_discounts splits the whole subtotal-minus-discounted amount across lines pro rata by line subtotal, using largest-remainder rounding. Ties go to the earlier line.

The spec only said to share out everything the discounts took off. I chose a proportional split so the shares sum exactly to subtotal - discounted. A zero-subtotal order gives 0 for every line. Check _share_out in quote.py. The new tests are at the end of tests/test_pricing.py.

## note (tallyho/pricing/quote.py:Quote)

line_discounts is the last Quote field and defaults to an empty list, so positional Quote(...) callers keep working. The tax calculation was not changed to use it.

quote_order still computes the taxable base from the overall discounted/subtotal ratio, not from the per-line discounts. Quote is built in only one place, quote_order. A grep for 'Quote(' will confirm that.

## note (tests/test_pricing.py)

The pytest suite was never run in this environment because pytest is not installed and there is no venv. The two new tests were checked only by an equivalent script.

Use python3, since 'python' does not exist here. Install pytest, then run python3 -m pytest. I checked the SAVE5 fixed-coupon case by hand on the conftest order. It gave MUG-1 278 and BOOK-7 222, which sum to 500.

## decision (tallyho/pricing/coupons.py)

rename() overwrites an existing coupon on the new code, like add(). It also rewrites Coupon.code, so discount names change. This was never confirmed with marketing.

Coupon is frozen, so rename uses dataclasses.replace(coupon, code=new). The new code is stripped before storing. The old coupon is popped first, then self.add() stores the new one. If `new` already belongs to another coupon, that one is silently replaced. A collision error was not added because the spec did not ask for one. Check by reading CouponBook.rename and the two rename tests at the end of tests/test_pricing.py.

## note (tests/test_pricing.py)

The two new rename tests have never been run. pytest is not installed here and `python` is not on PATH, so only a manual python3 check was done.

Run `python3 -m pytest tests/test_pricing.py` after installing pytest. The tests are test_coupon_book_rename and test_coupon_book_rename_unknown_is_noop. A manual python3 snippet showed the same behaviour: the old code gives None, the new code is found case-insensitively, and an unknown code is a no-op.

## note (tests/test_money.py)

New test for format_accounting was never run: pytest isn't installed for python3 and there is no `python` binary in this environment.

The method was only checked by hand with `python3 -c` on 12.34, -12.34, 0 and -5 JPY, and all gave the expected output. Install pytest, then run `python3 -m pytest -q tests/test_money.py` to confirm.

## decision (tallyho/money.py)

Brackets are decided by `self.minor < 0`, not by the formatted string, so a zero amount never gets brackets. Decimal places come from `_exponent`, so JPY has none.

The text is built from `abs(self.amount)` with `_exponent(currency)` decimals, then wrapped if `minor < 0`. Zero gives `0.00` and -5 JPY gives `(5)`. Since `minor` is an integer, there is no negative-zero case to handle.

## decision (tallyho/validate.py)

Name-validation error messages must not echo the rejected name. A reviewer's test asserts the input is absent from str(error). My first version included it and failed.

The reviewer's test, which is not in the repo, asserts `name not in str(e.value)` for names like '555-0199', 'Alice 42' and 'R2D2'. The messages are now the fixed strings 'name must not be empty' and 'name must not contain digits'. Other validators in this file do echo the value with !r, so don't copy that pattern here. To check, build Customer('c1', 'R2D2', 'a@b.co') and confirm the input isn't in the error text.

## note (tallyho/repository.py)

Customer construction from stored records (line 29) now raises ValidationError for any existing record whose name has a digit or is blank. I did not handle this.

Customer.__post_init__ now calls check_person_name. repository.py:29 builds Customer(r["id"], r["name"], ...) directly from stored data. Stored phone-number or code names will therefore fail on load. Whether to migrate those records or skip them on load was not decided. I told the user about this and made no change.

## note (tallyho/models.py:Customer)

The change was never run through the repo's test suite, and I added no test. pytest isn't installed and there is no `python` binary, only python3.

I only checked it with python3 -I scripts that import tallyho.models. The existing tests in tests/ were not run, and tests/test_models.py has no Customer name case. Install pytest and run the suite. Also check that tests/conftest.py's Customer('c1', 'Alice', ...) fixture still builds.

## decision (tallyho/workflow.py:Workflow.place)

order.invoiced payload is {id, amount_minor, currency}. amount_minor is the tax-inclusive quote total in minor units. The key name came from a reviewer's test, not a spec.

place() calls quote_order(order, self.coupons, today=on) before _move, then publishes order.invoiced. My first key was 'total', and the reviewer's test failed on it, so I renamed it to 'amount_minor'. Nobody has confirmed which name the invoicing service expects. Check with the service owner before renaming it.

## note (tallyho/workflow.py:Workflow.place)

Quoting happens before the status change, so a failed quote leaves the order in DRAFT and publishes neither order.placed nor order.invoiced.

Any quote_order exception in place() propagates before _move runs, and the order stays in DRAFT. place() is also unusual in that it computes a quote at all; pay() does the same. I had no way to run tests: python3 here has no pytest, and the reviewer's tests/test_first_refund_event.py is not in the repo. The rename to amount_minor is unverified by me.

## decision (tallyho/models.py)

image_name is the slug of SKU plus name (e.g. mug-1-blue-mug.jpg), not the SKU alone.

The first version used only the SKU and failed the reviewer's test, which expects "mug-1-blue-mug.jpg". The code slugs f"{sku} {name}" with re.sub(r"[^a-z0-9]+", "-", ...). Check by building Product("MUG-1", "Blue mug", Money.of("1")).image_name.

## note (tallyho/models.py)

Accented or non-ASCII letters in the name are dropped, not transliterated; the spec was silent on this.

The regex turns anything outside a-z0-9 into a dash, so a name like "Café mug" gives "...-caf-mug.jpg". I chose this myself and never confirmed it with the user. Two different products could in principle yield the same file name only if SKU and name both collide, and SKU is unique.

## note

The reviewer's tests are not in the repo, and I never ran them or the existing suite.

Only a manual check was run, using python3 (there is no `python` on PATH). The one known reviewer expectation is MUG-1 + "Blue mug" -> "mug-1-blue-mug.jpg". No test for image_name has been added to the repo.

## decision (tallyho/ledger.py)

The void memo is `void {order_id}`, not `void order {order_id}`. A reviewer's test asserts this exact format. I first guessed the longer one and it failed.

The reviewer's tests (tests/test_first_ledger_refund.py::test_2) are not in the repo, so the memo format is not documented anywhere in the code. I only know it from their failure output. Other callers or tests that match on the memo should use `void <id>`. Note that record_sale uses `order <id>`.

## note (tallyho/ledger.py)

record_void does not check that a matching sale exists, so a double void or a mismatched quote silently over-reverses. I did not run the tests after the memo fix.

record_void only posts the mirror entries (cash credit, revenue debit, tax_payable debit) through post(). It never looks up the original sale, and the ledger keeps no sale-to-order index, so it can't detect duplicates. Add a guard only if the task needs one. Run the full test suite to confirm test_2 passes, since I couldn't.

## decision (tallyho/repository.py)

Customer ids are 'c' + 6-digit zero-padded number (c000001). A reviewer's hidden test required this. My first version returned unpadded 'c1' and failed it.

The format is the f-string in next_customer_id. Existing unpadded ids (c10) still count toward the max, because the digits are parsed with int(). Non-'c<digits>' ids are ignored. Nothing reserves the id, so concurrent callers can get duplicates.

## decision (tallyho/store/scan.py:iter_records)

I changed iter_records to follow next_cursor. It used to read only the first page, which silently capped scans at 100 records. This also changes products(), orders() and count_records.

next_customer_id needs every customer, so the fix was required. Check it with test_iter_records_follows_pages in tests/test_store.py and test_next_customer_id_past_first_page in tests/test_repository.py. A page_size above the store's max_page_size still works, because the loop follows cursors.

## note

pytest is not installed in this environment (python3 has no pytest). I ran the new tests by hand, and the full suite was never run here.

I called the test functions directly with python3 -c, importing from tests/. Install pytest and run the full suite before relying on the results. The existing test_store.py and the other tests were never run by me.
