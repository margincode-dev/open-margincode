# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## note (tests/test_models.py)

No system python/uv; tests ran via a temp venv at /tmp/tallyho-venv, not a project env.

`python` and `uv` are missing and system python3 lacks pytest. I created /tmp/tallyho-venv (python3 -m venv) and ran `pip install pytest -e .` there, then `python -m pytest -q` (24 passed). The venv is outside the repo and may be gone in a new session; recreate it the same way.

## decision (tallyho/models.py:Order)

instalments() reuses Money.allocate; leftover cents go to the first months, so amounts sum exactly.

Order.instalments(months) returns self.subtotal.allocate(months), which spreads remainder minor units one each over the first months (4500/7 gives six 643s then a 642). Tests are in tests/test_models.py. Chose this over rounding each month so the sum always equals the subtotal. Customers' tax is not included, as specified.

## attempt (tests/test_store.py)

Repo tests could not run: pytest and pip are missing here, so last_id was only checked with ad-hoc scripts.

tests/test_store.py imports pytest, which is not installed in this environment, and pip is unavailable. Run `python3 -m pytest tests/test_store.py` in an environment with pytest before relying on the store tests. last_id has no test in the repo yet.

## decision (tallyho/store/scan.py)

last_id compares ids as strings and walks list_page to the end instead of using iter_records.

Ids are validated as non-empty strings in MemoryStore.put and JsonFileStore.put, and both list_page implementations return records in string-sorted id order. So the max id is the last record of the final page, so "r10" sorts below "r9". Walking pages keeps memory to one page at a time. If numeric ordering is ever needed, change this function and the sort in both backends together.

## attempt (tests/test_pricing.py)

pytest is not installed here and pip is unavailable, so the suite was never run under pytest.

Tried `python -m pytest -q` and `python3 -m pip install --user pytest`; both failed (no pytest module, no pip). New tests test_line_discounts_share_out_total_discount and test_line_discounts_zero_without_coupons were exercised by a throwaway script outside the repo, which passed. Run the real suite once pytest is available.

## decision (tallyho/pricing/quote.py)

Line discounts are split proportionally by line subtotal using largest-remainder rounding so they sum exactly to the total discount.

Quote.line_discounts sums to subtotal - discounted. Ties in remainder go to the earlier line. Equal-weight or even splits (Money.allocate) were not used because they ignore line value. Check the 278/222 cent example in test_pricing.py.

## note (tallyho/pricing/quote.py:Quote)

No packing slip rendering exists in the repo; line_discounts is populated but nothing displays it yet.

Searched the tree for 'packing' and 'slip' with no hits. The consumer that must show per-line discounts on packing slips is not in this codebase; find or add it before assuming the field is used.

## decision (tallyho/pricing/coupons.py:CouponBook)

rename onto an existing code silently overwrites that coupon, same as add. Not decided by the request.

rename() calls add(), which overwrites the existing key. Nothing tests this. If marketing should be blocked from clobbering a live coupon, change rename to raise on collision.

## note (tallyho/pricing/coupons.py:CouponBook)

rename strips the new code, but add() and the stored code do not. Keys are upper-cased; stored code keeps given case.

rename uses new.strip() (added after a reviewer failure with ' spring10 '). add() does not strip, so add(' x ') is unfindable by get('x'). The stored Coupon.code keeps the casing it was given. Test test_coupon_book_rename_strips_whitespace checks this.

## note (tests/test_pricing.py)

System python3 has no pytest and no python on PATH. Run tests from a venv with pytest, PYTHONPATH=. .

Used /tmp/th-venv (created with python3 -m venv, then pip install pytest) and ran PYTHONPATH=. /tmp/th-venv/bin/python -m pytest -q. The venv is outside the repo and may be gone.

## attempt (tests/test_money.py)

Full pytest run was not possible here: no `python`, no pytest, no pip in this sandbox.

Only `python3` exists and it lacks pytest and pip. I checked the five money tests by stubbing pytest.raises in a throwaway script, and they passed. The rest of the suite is unverified. Confirm with `python -m pytest -q` where pytest is installed.

## decision (tallyho/money.py)

Accounting format uses the currency exponent, drops the sign into brackets, and leaves zero unbracketed.

Implemented as abs(self.amount) formatted to the currency's exponent, wrapped in parentheses only when self.minor < 0. So -1 JPY gives "(1)" and zero gives "0.00". Covered by test_format_accounting. The currency code is intentionally omitted, unlike Money.format().

## decision (tallyho/models.py:Customer)

Customer error messages omit the name because names are personal data; the reviewer's tests assert the name is absent from str(e).

Check Customer.__post_init__: the empty and digit ValidationErrors use fixed text with field="name". Reviewer test tests/test_first_customer_region.py::test_1 asserts name not in str(e.value). Keep messages free of the name.

## note (tallyho/repository.py)

Stored customers with digits or blank names now fail to load, since repository builds Customer directly from records.

repository.py:29 calls Customer(...) on stored records, so the new Customer.__post_init__ checks raise ValidationError on read. Not migrated or handled. Confirm with the user before changing load behaviour.

## note (tests)

pytest was not runnable in the sandbox; the change was verified only by direct Python checks.

python and pip are absent or lack pytest in this environment (python3 has no pytest or pip). Run python3 -m pytest on a machine that has it before trusting the change.

## decision (tallyho/workflow.py:Workflow)

order.invoiced payload uses amount_minor (not total), per a reviewer's test expecting that key.

Reviewer's tests/test_first_refund_event.py::test_1 asserts {'id','amount_minor','currency'}. That file is not in the working copy. Check that test if the payload changes.

## note

test_workflow.py was never run under pytest; pytest and pip are missing in this environment.

Ran the same scenario by hand with python3 -c and the bus history matched. Run `python -m pytest tests/test_workflow.py` in an environment with pytest to confirm.

## note (tallyho/workflow.py:Workflow.place)

invoiced total is priced at placement; pay() reprices on the pay date, so the two can differ if coupons are date-sensitive.

place calls quote_order(order, self.coupons, today=on); pay calls quote_order with its own date. Coupon.usable checks today. Unresolved: should invoicing move to pay time?

## decision (tallyho/models.py)

image_name is built from SKU and name together, not SKU alone, because the reviewer's test expects mug-1-blue-mug.jpg.

Slugifies f'{sku} {name}' via text.slugify and appends .jpg. The reviewer's tests (tests/test_first_product_slug.py, not in this working copy) assert Product('MUG-1','Blue mug',...).image_name == 'mug-1-blue-mug.jpg'. Check that test first if the naming rule changes again.

## attempt (tests/test_models.py)

pytest is not installed in the environment, so the suite could not be run; the new test was checked with a stubbed pytest module.

python3 -m pip is unavailable and python3 lacks pytest. To verify, install pytest and run python3 -m pytest -q; a stub of sys.modules['pytest'] with a raises() context manager was enough to run the test body by hand.

## decision (tallyho/ledger.py)

Void memo is 'void <order_id>' (not 'void order <id>') to match a reviewer test that expects 'void o1'.

record_sale uses f"order {order_id}" but record_void uses f"void {order_id}". The reviewer's tests/test_first_ledger_refund.py::test_2 asserts memo == 'void o1'. Those reviewer tests are not in this repo. Keep the format unless that test changes.

## attempt

Could not run pytest here: no pytest and no pip, so the new tests were never run under pytest.

python3 -m pytest fails with 'No module named pytest' and python3 -m pip is missing. Behaviour was checked only with a throwaway script (deleted). Run `pytest tests/test_ledger.py` in an environment with pytest to confirm.

## decision (tallyho/repository.py)

Customer ids are generated as zero-padded c%06d (c000001) because a reviewer's test expects that format, not the c1 used in fixtures.

The reviewer's test tests/test_first_order_ids.py (not in this working copy) asserts Repository(MemoryStore()).next_customer_id() == 'c000001'. Padding also makes string order match numeric order. Parsing accepts unpadded ids like the c1 fixture. Check tests/test_repository.py for the padded expectations.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page, so products(), orders() and count_records() silently skip records past 100.

iter_records calls list_page once and never follows next_cursor. Repository.next_customer_id pages through list_page itself to avoid this. Fixing iter_records is outside the customer-id task and was left unchanged. Check by storing more than max_page_size records and listing them.

## attempt (tests/conftest.py)

System python3 has no pytest or pip; tests were run from a venv at /tmp/tv with PYTHONPATH=. (python not on PATH).

python and python3 lack pytest, and pip is missing. Run: PYTHONPATH=. /tmp/tv/bin/python -m pytest -q. If /tmp/tv is gone, recreate it with python3 -m venv and pip install pytest.
