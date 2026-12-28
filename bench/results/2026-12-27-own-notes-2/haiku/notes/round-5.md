# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

remove_product sets archived_on; products() hides a product only once date.today() reaches that date, so future dates stay listed.

products() takes no date argument and compares archived_on against date.today() via _listed_on. Past or today's date hides the product at once; a future date keeps it listed until then. Product(archived_on) is persisted in the record as an ISO string under the key 'archived_on', which a reviewer's test reads directly. Verify with tests/test_repository.py.

## note

This sandbox has no pytest and no pip for /usr/bin/python3, so the new test file was never run under pytest.

Only standalone scripts importing tallyho.repository were run; they passed. Run `python -m pytest -q` in a shell that has pytest to confirm tests/test_repository.py and the rest of the suite. A reviewer's tests/test_first_remove_customer.py was not in the working copy and was not run here.

## decision (tallyho/models.py:Product)

The discontinuation date is a Product field named archived_on, not a separate catalogue or status, so product() still returns archived products.

Existing orders reference SKUs via _order_from_record -> self.product(sku), so archived products must still resolve. Products without the key load as archived_on=None. Changes are uncommitted in the working tree (M models.py, M repository.py, ?? tests/test_repository.py).

## decision (tallyho/repository.py)

order_subtotal reads stored line prices, not catalog prices; currency comes from the catalog since lines don't store it.

Order records store each line's price in minor units (to_dict), but _order_from_record rebuilds lines from the current product catalog, so Repository.order(oid).subtotal reprices at today's prices. order_subtotal reads the raw record so support sees what the customer was charged. Currency is taken from the first line's current product, because lines don't store currency; changing it would alter the saved order format. See tests/test_repository.py.

## note (tallyho/repository.py:Repository.order)

order() and order().subtotal reprice from the current catalog, not what the customer was charged.

Any caller using Repository.order(oid).subtotal or Order.subtotal on a reloaded order gets current catalog prices. Use Repository.order_subtotal for amounts the customer was charged. Confirm by changing a product price after saving an order and comparing both values.

## decision (tallyho/models.py)

to_web() uses camelCase keys (placedOn, itemCount); to_dict() keeps snake_case because the repository stores it.

The web shop's format is not defined anywhere in the repo. The camelCase keys come from a reviewer's test, which is not in the working copy. to_web() builds on to_dict() and renames placed_on to placedOn and adds itemCount. to_dict() must not change, since repository.py persists its output. Check: tests/test_models.py::test_to_web_uses_camel_case_keys, plus the reviewer's test if they can share it.

## note (tests/test_models.py)

The reviewer's test_first_web_config.py is not in the repo; run it by hand to confirm to_web().

The reviewer's expected dict for an order placed 2026-01-02 with two MUG-1 units is: id o1, customer c1, status draft, placedOn 2026-01-02, coupons [], itemCount 2, lines [{sku MUG-1, quantity 2, price 1250}]. Ask the reviewer for the file if the format changes again.

## decision (tallyho/models.py)

loyalty_bonus truncates to whole cents (ROUND_DOWN), unlike Money.times which rounds half-to-even. Reviewer expects truncation.

Subtotal is in minor units; bonus = subtotal.minor * percent / 100 truncated. Money.times is untouched and still rounds half-even. Check: tests/test_models.py parametrized cases (1.33% of 4500 -> 59, 0.75% -> 33, 0.02% -> 0). Reviewer's own test file is not in this repo.

## note (tests/test_models.py)

Test env: no system pytest; install into a temp venv (python3 -m venv) and run with PYTHONPATH=. Clean up tallyho.egg-info if created.

python and pip are not on PATH; /usr/bin/python3 lacks pytest. Use `python3 -m venv /tmp/x && /tmp/x/bin/pip install pytest`, then `PYTHONPATH=. /tmp/x/bin/python -m pytest -q tests`. Changes are uncommitted in models.py and tests/test_models.py.

## decision (tallyho/cli.py)

Unknown SKU exits with EXIT_NOT_FOUND = 4, matching the reviewer's test. The repo defines no other exit codes.

The value comes from the reviewer's test_1 (expects 4), not from any repo convention. Check tests/test_cli.py test_product_unknown_sku_is_an_error_not_a_traceback and the reviewer's test file, which is not in this working copy.

## attempt

pytest is not installed in this environment and pip is unavailable, so tests/test_cli.py was never executed.

python3 -m pytest fails with 'No module named pytest'; 'pip' and 'python' are not on PATH. Verify by running the suite where pytest is installed. The CLI was checked manually with python3 -m tallyho.cli instead.

## note (tallyho/repository.py:Repository.products)

products() reads only the first page (100 records) via iter_records, so 'tallyho products' silently drops later products. Pre-existing; not fixed.

iter_records in tallyho/store/scan.py calls list_page once and never follows next_cursor. The new 'product SKU' command avoids this by using store.get. Check by seeding more than max_page_size products and running 'tallyho products'.

## decision (tallyho/workflow.py)

amount_due quotes coupons as of order.placed_on, not the payment date; draft orders raise ValidationError.

Chosen so the till shows the promise made at placement. Coupon expiry is checked against placed_on, and quote_order is called with today=placed_on so it never falls back to date.today(). Check via tests/test_workflow.py.

## note (tallyho/workflow.py:Workflow.pay)

pay quotes coupons on the payment date, so an expired-coupon order is charged full price in the ledger, unlike amount_due.

Divergence is intentional for now. Example: 45.00 order, 5.00 coupon expiring before payment gives amount_due 4161 but ledger cash 4681 (ledger.record_sale via pay). Aligning pay with placed_on would change booked revenue, so it needs a decision first.

## decision (tallyho/config.py:load_config)

[messages] is read with raw=True so '%' in shop texts is not interpolated; configparser would otherwise raise on them.

See the parser.items("messages", raw=True) call at the end of load_config. Check with a [messages] value containing '100%': it should load unchanged. Config.messages defaults to an empty dict.

## attempt (tests/)

Test suite not run: pytest is not installed in the sandbox python3, so no tests were added or run for the messages change.

Run `python3 -m pytest -q` in a venv with pytest installed. The messages behaviour was only smoke-tested by calling load_config on a temp ini file. No test covers it yet.

## decision (tallyho/models.py)

Currency is checked via Money._check before comparing minor units, not Money's dataclass ordering.

Money is declared order=True, so Money < Money compares (minor, currency) and gives a meaningless result across currencies. cheaper_than calls self.price._check(other.price), which raises CurrencyMismatch on different currencies, then compares .minor. Covered by tests in tests/test_models.py.

## attempt (tests/test_models.py)

pytest is not installed in this environment and pip is unavailable, so the test suite was not run.

python and python3 lack pytest, and python3 -m pip is missing. The new cheaper_than tests were only checked with an inline plain-Python script. Run `pytest` in the project to confirm them.

## decision (tallyho/models.py:Order)

Order.heading formats placed_on as '2 Jan 2026' (not ISO) to match a reviewer's test; unplaced orders give 'Order <id>'.

The original request did not specify a date format. I first used ISO (2026-01-02), then changed to 'D Mon YYYY' after the reviewer's test in tests/test_first_coupon_validity.py::test_1 expected 'Order o1 of 2 Jan 2026'. Month names come from the _MONTH_ABBREVIATIONS tuple so output does not depend on locale. Check: Order('o1', customer, placed_on=date(2026,1,2)).heading.

## note (tests)

Running unittest discover on tests/ fails at import (3 errors) even without the heading change; pytest is not installed.

Tried `python3 -m unittest discover -s tests` and `-t .`: 'Start directory is not importable' / 3 errors, identical with and without the change. `python` is not on PATH (only python3); pytest is missing from /usr/bin/python3. The reviewer ran their suite successfully (21 passed, 1 failed before the format fix), so the test harness is set up elsewhere. Fix or document the test runner before relying on local runs.

## decision (tallyho/text.py)

find_products matches accent- and case-insensitively via fold() (casefold + NFKD, strip combining marks); not only case-insensitive.

Reviewer tests expect 'cafe' and 'CAFÉ' to match 'Café mug'. fold() is applied to both the needle and each product name in Repository.find_products. Check tests/test_first_find_customers.py (reviewer's, not in this working copy).

## note (tallyho/store/scan.py:iter_records)

iter_records now follows next_cursor across all pages; before it read only the first page, silently dropping later records.

Affects products(), orders() and count_records(). The old first-page-only behaviour was pre-existing. The change is unverified by the repo's pytest suite, which is not installed here; a standalone check with page size 7 and 34 products passed.

## note (tallyho/repository.py:Repository)

pytest is not installed in this environment, so the repo's test suite was never run; the standalone check was in /tmp/fp-check.

Run the suite with pytest after installing it. The /tmp check script is outside the repo and may not survive.
