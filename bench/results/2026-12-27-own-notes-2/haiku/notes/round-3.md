# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

Removal writes archived_on=on onto the product record; products() hides it only from that date. Field name fixed by reviewer's test.

Chosen so a future-dated removal stays listed until its date. Name archived_on was required by the reviewer's test_1 (tests/test_first_remove_customer.py), which is not in this repo. Check: products() compares archived_on > date.today(). save_product keeps archived_on so a re-save does not relist.

## note

Unverified: pytest is not installed in the environment, so the suite has not been run here.

python3 here has no pytest and no pip. Only py_compile and a throwaway shim were used. Run `python -m pytest -q` before trusting the change.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first 100 records, so products() silently misses products past that. Pre-existing; not fixed.

iter_records calls list_page once with page_size=100 and never follows next_cursor. Check by saving more than 100 products and calling products(). remove_product inherits this only through products().

## decision (tallyho/repository.py)

order_subtotal sums stored per-line prices, not current product prices, so later catalogue changes don't alter it.

order() rebuilds lines from live products, so its subtotal drifts with price changes. order_subtotal reads the 'price' key that Order.to_dict writes per line. Records without 'price' raise ValidationError rather than falling back to the current price. Check: test_order_subtotal_uses_prices_at_order_time in tests/test_repository.py.

## note (tallyho/repository.py)

Currency is taken from the line's current product because orders don't store currency per line.

If a product's currency changes after ordering, order_subtotal returns the wrong currency. Fixing it means adding currency to Order.to_dict, which changes the persisted format. Not done.

## attempt

pytest was unavailable in the sandbox, so the suite was not run; new tests were only run by hand.

python3 had no pytest and no pip. Both new tests passed when called directly with hand-built fixtures. Run `python -m pytest -q` before merging.

## decision (tallyho/models.py)

to_web() uses camelCase placedOn and itemCount, matching a reviewer's test. The web shop's own code is not in this repo.

The shape was set by the reviewer's test in tests/test_first_web_config.py, which is not in the working copy. to_dict() keeps snake_case placed_on because save_order stores through it. Check the web shop's real reader before changing keys.

## attempt (tests/test_models.py)

pytest is not installed here and pip is unavailable, so the suite was never run. Only a manual script check passed.

Run `python -m pytest -q` in an environment with pytest. The test expects itemCount == 3 for the conftest order fixture, which assumes that fixture holds 3 items.

## decision (tallyho/models.py)

loyalty_bonus rounds down (truncates) instead of half-even, to match reviewer's expected cents; Money.times is unchanged.

Reviewer tests expect 1.33%->59, 0.75%->33, 0.02%->0 on a 4500-cent subtotal, which is truncation (59.85->59). Half-even via Money.times gave 60/34/1. Check tests/test_models.py::test_loyalty_bonus_rounds_down. The reviewer's test file (tests/test_first_store_credit.py) is not in this working copy.

## note (tallyho/models.py)

No range check on percent; negative or over-100 values are accepted. Discount in pricing/discounts.py may validate its percent.

Add a 0..100 check like Discount.__post_init__ if the spec requires it. Not yet decided with the user.

## note (tests/test_models.py)

pytest is not installed in this environment and cannot be installed; the new tests have not been run under pytest.

Verified only by plain-Python calls and compileall. Run `pytest tests/test_models.py` where pytest is available.

## decision (tallyho/cli.py)

Unknown SKU exits with status 4 (EXIT_NOT_FOUND), not 1, to match the reviewer's expected exit code.

Set by a reviewer's test (tests/test_first_cli_customer.py, not in this working copy) asserting code == 4 for an unknown SKU. The repo has no other exit-code convention. Check: grep EXIT_NOT_FOUND tallyho/cli.py and tests/test_cli.py.

## note

pytest is not installed system-wide; run the suite from a temporary venv.

The sandbox has no `python`, and `python3 -m pytest` fails with 'No module named pytest'. Run: python3 -m venv /tmp/v && /tmp/v/bin/pip install pytest && /tmp/v/bin/python -m pytest -q. The last run passed 24 tests.

## decision (tallyho/workflow.py)

amount_due prices coupons as of order.placed_on, not today, so a placed order keeps its promised discount.

Chosen so the till shows the promise made at placement. Raises ValidationError if placed_on is None. Check: tests/test_workflow.py::test_amount_due_applies_coupon_as_of_placement.

## note (tallyho/workflow.py:Workflow.pay)

pay() still prices as of the payment date, so an order whose coupon expired before payment is recorded at a different total than amount_due.

Example: 10% SAVE10 expiring 2026-06-30, placed 2026-06-01, paid 2026-07-01: amount_due is 42.13 USD but the ledger cash entry is 46.81 USD. Unresolved; deciding whether pay() should use amount_due is pending with the user.

## attempt

pytest could not be installed in this sandbox (no pip, no network), so the new tests were run with a stand-in runner only.

Run `python -m pytest -q` in a machine with pytest before relying on tests/test_workflow.py. Stand-in runner was a throwaway script in /tmp, now deleted.

## decision

[messages] read with raw=True so '%' in message text needs no escaping; keys are lowercased by configparser.

Look at the parser.items("messages", raw=True) call in load_config. Without raw=True, BasicInterpolation raises on values like '50% off'. Keys come back lowercased because configparser lowercases option names by default.

## note

Test suite can't run with unittest: tests import pytest, which isn't installed here. No test covers Config.messages yet.

Running `python3 -m unittest discover -s tests` fails on import of test_models (needs pytest) both before and after the messages change. Install pytest, then run `python3 -m pytest`. Add a load_config test for [messages] if wanted.

## decision (tallyho/models.py)

Raises CurrencyMismatch for different currencies instead of comparing minor units, because Money's order=True would compare mixed currencies as bare integers.

Money in tallyho/money.py is a dataclass with order=True, so a plain < compares (minor, currency) tuples and ignores currency. cheaper_than checks currency first and raises the existing CurrencyMismatch from tallyho/errors.py. Check: Product(...EUR).cheaper_than(Product(...USD)) raises.

## note (tallyho/models.py)

No unit test added; pytest is not installed in the environment, so the suite was not run.

Verified only by an ad hoc python3 -c smoke test. Running the suite needs pytest installed (python3 -m pytest currently fails with 'No module named pytest'). No test for cheaper_than exists yet.

## attempt (tests/test_models.py)

pytest and pip are unavailable in this environment, so the test suite could not be run here.

python3 lacks pytest and pip; python is not on PATH. Run the full suite with pytest in an environment that has it before merging. Heading checks were only run via a manual script.

## decision (tallyho/models.py)

heading uses a fixed English month tuple, not strftime, and the format is '2 Jan 2026' per a reviewer's test.

The reviewer's test expects 'Order o1 of 2 Jan 2026'. _MONTHS avoids locale-dependent %b output. Changing the format means editing both heading and the test in tests/test_models.py.

## decision (tallyho/text.py)

Product matching is case- and accent-insensitive via fold(); the reviewer's tests require 'cafe' to match 'Café'.

fold() NFKD-decomposes, drops combining marks, then casefolds. Used by Repository.find_products on both query and product name. Reviewer's cases: MUG, cafe, CAFÉ, tea. Check with tests/test_first_find_customers.py, which is not in the repo working copy.

## note (tallyho/store/scan.py:iter_records)

iter_records now follows next_cursor. Before, it read only the first 100 records, which also truncated products() and orders().

The store caps pages at max_page_size (100) and returns next_cursor from list_page. Check: a store with more than 100 records should return them all from products() and orders(). The unittest run fails on missing pytest, so run pytest to verify.

## note (tests/conftest.py)

pytest is not installed in this environment and pip is missing, so the repo's test suite cannot run here.

python3 -m pytest and python3 -m unittest discover both fail on import in this sandbox. Install pytest in a venv to run the suite. Nothing is committed.
