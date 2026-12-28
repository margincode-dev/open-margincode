# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

Removal is soft: sets archived_on date on the record, never deletes, so orders still load. Hidden once date.today() >= on.

Orders reference SKUs and _order_from_record calls product(sku), so deleting would break them. products() filters on archived_on <= date.today(), so a future 'on' stays listed until that day. Check: tests/test_repository.py.

## decision (tallyho/repository.py:Repository.save_product)

Field is named archived_on (renamed from discontinued_on); save_product carries it over so re-saving doesn't relist.

A reviewer's test reads store.get('products', sku)['archived_on'] directly, so the stored key is a contract. save_product copies archived_on from the existing record because product_to_record omits it. Check: tests/test_repository.py::test_resaving_product_keeps_it_removed.

## note (tallyho/store/scan.py:iter_records)

Pre-existing: iter_records reads only the first page (<=100 records) and ignores next_cursor, so products()/orders() truncate.

It calls store.list_page once with cursor None and never follows Page.next_cursor. Not touched by this change. Verify by inserting more than max_page_size products into MemoryStore and counting products().

## attempt

pytest is not installed and pip is unavailable here; the new test was never run, only checked by a standalone script.

Run `python -m pytest -q` before trusting the suite. The standalone check covered the same logic and passed, but it is not the test file. Test imports: OrderStatus comes from tallyho.models, not the package root.

## decision (tallyho/repository.py)

Sums stored per-line prices, not catalog prices; currency is taken from the live catalog because orders don't store it.

to_dict() writes each line's price (minor units) but no currency. Legacy records without a 'price' key raise KeyError on purpose rather than falling back to the current catalog price. A product whose currency changed would report the new one. Storing currency per line would fix this but changes the saved format.

## decision (tallyho/models.py)

to_web() uses camelCase keys (placedOn, itemCount) for the web shop; it does not include item_count or placed_on.

Set by the reviewer's expected output in tests/test_first_web_config.py, which is not in the working copy. to_web() calls to_dict(), pops placed_on into placedOn, and adds itemCount = item_count(). Check that test against this method.

## attempt (tests/test_models.py)

Earlier test expected item count 4; the order fixture actually has 3 (2 mugs + 1 book). Fixed.

The count comes from the order fixture in tests/conftest.py. Confirm it still gives 3 before changing the expected value.

## note (tests/test_models.py)

pytest is not installed in this sandbox, so the suite was never run here. Only scripted checks were run.

Run `python -m pytest -q` in an environment with pytest. Changes are uncommitted in the working tree.

## decision (tallyho/models.py)

loyalty_bonus truncates to whole minor units instead of rounding, matching the reviewer's expected cents (1.33% of 4500 → 59).

Implemented as int(Decimal(subtotal.minor) * Decimal(str(percent)) / 100), so it floors toward zero. Money.times still rounds half-even and was left unchanged. Verify with the parametrized test_loyalty_bonus_truncates in tests/test_models.py.

## attempt (tests/test_models.py)

Could not run pytest: no python on PATH, python3 lacks pytest and pip; tests were unverified.

The environment had no `python` binary, and `python3 -m pytest` and `python3 -m pip` both failed. Run `pytest tests/test_models.py` in an environment that has the dependencies to confirm the change. The reviewer's test file was not in the working copy.

## decision (tallyho/cli.py)

Unknown SKU exits 4, not 1; chosen to match a reviewer's test, since the repo documents no exit-code scheme.

cmd_product returns 4 on NotFound, and tests/test_cli.py expects 4. Nothing else in the repo sets exit codes. The value came from a reviewer's test that is not in this working copy. If the shop defines a convention, check it and update both places.

## decision (tallyho/cli.py)

Product line is tab-separated: SKU, name, price. Chosen so scripts can split fields.

Output is f"{p.sku}\t{p.name}\t{p.price}" with Money formatted as '12.50 USD'. Names containing tabs would break splitting. The format is asserted in tests/test_cli.py::test_product_prints_sku_name_and_price.

## note

System python3 has no pytest or pip. Run the suite from a venv, e.g. /tmp/tvenv with pytest installed.

python3 -m pytest fails with 'No module named pytest', and pip is missing from /usr/bin/python3. I created /tmp/tvenv with python3 -m venv and installed pytest there; /tmp/tvenv/bin/python -m pytest -q then passed 23 tests. The venv is outside the repo and may be gone in a new environment.

## decision (tallyho/workflow.py)

amount_due prices coupons as of order.placed_on, not today; pay() still uses the payment date.

Chosen so the till matches what was promised at ordering. Coupon expiry is judged at placement. pay() calls quote_order(today=on) and was left unchanged, so coupons expiring between order and payment can make till and ledger differ. Check tests/test_workflow.py::test_amount_due_judges_coupons_as_of_placement. Open question for the user: should pay() use placed_on too?

## note

System python3 lacks pytest; run tests from a venv (e.g. /tmp/tallyho-venv).

/usr/bin/python3 has no pip or pytest and `python` is absent. Create a venv, pip install pytest, then run python -m pytest -q. Baseline plus new tests: 24 passed. The /tmp venv may not survive.

## decision (tallyho/config.py:load_config)

[messages] values read with raw=True so '%' in shop texts is not interpolated; other sections unchanged.

Check the parser.items("messages", raw=True) call in load_config. configparser lowercases keys, so 'Thanks' becomes 'thanks'. Not covered by a test.

## attempt (tests)

Test suite errors (3) before and after the change; pytest is not installed, so only unittest was run.

Run 'python3 -m unittest discover -s tests' on a clean checkout. It reports 3 errors with and without the messages change. Cause not investigated.

## decision (tallyho/models.py:Product)

cheaper_than uses Money subtraction, so mixed currencies raise CurrencyMismatch instead of comparing raw minor units.

Method is Product.cheaper_than in tallyho/models.py. It computes (self.price - other.price).minor < 0. Raw .minor comparison would silently compare USD cents to EUR cents. Verify by calling cheaper_than on a USD and EUR product: it should raise CurrencyMismatch.

## attempt (tests/conftest.py)

Test suite not run: pytest is not installed and unittest discover reports 3 errors.

Running python3 -m pytest failed with No module named pytest. python3 -m unittest discover -s tests gave 3 errors, probably from the pytest-style conftest.py. Not checked whether these errors predate the change. Install pytest and run the suite to confirm.

## decision (tallyho/models.py)

Heading formats placed date as '2 Jan 2026' via a fixed English month table, not strftime, to avoid locale dependence.

The reviewer's test expects 'Order o1 of 2 Jan 2026'. _MONTH_ABBREVIATIONS is a module-level tuple used instead of date.strftime('%b'). Check: tests/test_first_coupon_validity.py::test_1 should pass under pytest.

## attempt (tests)

Running tests with unittest discover gives 3 errors before and after the heading change; pytest is not installed here.

Run `python3 -m unittest discover -s tests` in the repo: it reports errors=3 on the untouched tree too, so they predate the change. The reviewer's pytest run reported 21 passed, 1 failed (now fixed). Install pytest to run the suite here.

## decision (tallyho/store/scan.py:iter_records)

iter_records now follows next_cursor across all pages; before it read only the first page, so products() and orders() silently truncated at page_size.

The old version called list_page once. Now it loops on next_cursor, so products(), orders() and count_records return every record. Check with a MemoryStore(max_page_size=7) holding 250 products; products() should return all 250.

## decision (tallyho/repository.py)

find_products matches case- and accent-insensitively via text.fold (NFKD, strip combining marks, casefold), so 'cafe' finds 'Café mug'.

Case-only folding failed the reviewer's tests. fold() lives in tallyho/text.py and is used on both the query and each product name. Check that find_products('cafe') matches 'Café mug' and that find_products('CAFÉ') matches 'Cafe table'.

## attempt

Full pytest suite was never run here: python3 has no pytest and pip is unavailable, so only ad-hoc scripts verified the change.

Run `python -m pytest -q` in an environment with pytest installed. The reviewer's test file is not in the working copy. The 23 existing tests are unverified after the iter_records and fold changes.
