# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

Removal is a soft delete: the product record stays with an archived_on date, and products() filters by today.

remove_product sets archived_on on the stored record instead of deleting it, so past orders still resolve via product(). products(category, today) hides a product once today >= archived_on; today defaults to date.today(). save_product copies archived_on forward so re-saving does not relist. Named archived_on because a reviewer's test asserts that key. Check: tests/test_repository.py.

## attempt

Could not run pytest in this environment: no pytest, no pip, python3 only.

python3 here is /usr/bin/python3 with no pytest and no pip. The new tests in tests/test_repository.py were never executed by pytest. Behaviour was checked only with a throwaway script. Run `python -m pytest -q` in an environment with pytest before relying on the change.

## decision (tallyho/repository.py)

Subtotal uses per-line prices stored at order time, not catalog prices that _order_from_record reloads.

Order.to_dict stores each line's price in minor units. _order_from_record reloads products from the catalog, so order(oid).subtotal reprices at today's prices. order_subtotal reads the stored line prices, so support sees what the customer was charged. Check: tests/test_repository.py changes the catalog price after ordering and asserts 4500 from order_subtotal and 21800 from order().

## note (tallyho/repository.py)

Order records store no currency; currency comes from current product records, and legacy records lack line prices.

to_dict writes no currency field, so order_subtotal takes currency from self.product(sku) as Order.currency does. A product whose currency changed after ordering would give the wrong currency. Records with no per-line 'price' raise KeyError rather than falling back to catalog prices. Fixing the currency needs a new field in to_dict, which changes the record format.

## attempt

pytest is not installed here, so the new tests were run through a stub-pytest script outside the repo; the full suite was not run.

python3 lacks pytest and pip. The new tests passed when run via a script that stubs the pytest module and calls the test functions directly. The existing suite has not been run. Run `python -m pytest -q` where pytest is available.

## decision (tallyho/models.py)

to_web() renames top-level keys to camelCase (placedOn, itemCount) while to_dict() stays snake_case. Lines entries are unchanged.

The web shop's expected shape came from a reviewer's test (tests/test_first_web_config.py, not in this repo), which expects placedOn and itemCount. Check by running the reviewer case, or ask the reviewer for the current shape. Don't change to_dict(); the CSV export and repository depend on its keys.

## attempt (tallyho/models.py)

Dead end: to_web() as to_dict() plus snake_case item_count was rejected by the reviewer's test, which expects camelCase.

The first version returned {**to_dict(), 'item_count': n}. The reviewer's test failed on 'item_count' vs 'itemCount' and 'placed_on' vs 'placedOn'. Don't go back to snake_case keys without confirming the web shop's format.

## note (tests/test_models.py)

No python on PATH here; run tests from a venv with pytest and -e . (created at /tmp/tallyho-venv, not in the repo).

python and python3 lack pytest, so install it into a venv: python3 -m venv /tmp/tallyho-venv && /tmp/tallyho-venv/bin/pip install pytest -e . Then run /tmp/tallyho-venv/bin/python -m pytest -q. Remove any tallyho.egg-info it creates before finishing.

## decision (tallyho/models.py)

loyalty_bonus truncates toward zero (ROUND_DOWN), not half-even like Money.times, to match reviewer expectations.

Reviewer tests expect floor of subtotal.minor * percent/100: 4500 at 1.33 -> 59, 0.75 -> 33, 0.02 -> 0. Money.times rounds half-even and gave 60/34/1, which failed. Check tests/test_models.py parametrized test_loyalty_bonus_truncates_to_minor_units.

## note (tests/test_models.py)

pytest is not installed here and pip is missing, so the suite was never run; only direct python checks were done.

Run `python3 -m pytest` in an environment with pytest before trusting the change. The reviewer's test file tests/test_first_store_credit.py is not in this working copy.

## decision (tallyho/cli.py)

Product-not-found exits 4, taken from the reviewer's test; the repo has no exit-code convention to check against.

cmd_product returns EXIT_NOT_FOUND (4) when repo.product raises NotFound, and prints 'tallyho: no product with SKU X' to stderr. Chosen to match tests/test_first_cli_customer.py, which lives outside this working copy and was not run here. Grep found no other exit codes in the repo, so confirm 4 against the other commands before changing it.

## note (tallyho/cli.py:main)

No __main__.py or console-script entry; python -m tallyho fails and pip is missing in the system Python.

tallyho is a package with no __main__.py and pyproject.toml has no [project.scripts]. Run the command via 'from tallyho.cli import main; main([...])' or in a venv. Tests need pytest installed in a venv: 'python3 -m venv V && V/bin/pip install pytest && V/bin/python -m pytest -q' (23 pass).

## decision (tallyho/workflow.py)

amount_due uses Quote.total (tax included) and judges coupons on placed_on, not today.

Chosen from the request 'what customers were promised when they ordered'. Pre-tax discounted amount would be Quote.discounted instead. Tests in tests/test_workflow.py assert the placement-date behaviour, so changing it means updating those.

## note (tallyho/workflow.py:Workflow.pay)

pay() prices with the payment date, so cash can differ from amount_due if a coupon expires in between.

pay() calls quote_order(order, self.coupons, today=on) and records quote.total in the ledger. amount_due uses placed_on. Left unchanged because the request was only to add amount_due. Check by placing an order with a coupon that expires before the payment date.

## note

Plain python3 has no pytest; run tests from a venv with pytest installed.

In this sandbox 'python' is absent and /usr/bin/python3 lacks pytest. A venv at /tmp/tallyho-venv with 'pip install -e . pytest' ran the suite: 25 passed. pip -e leaves tallyho.egg-info in the repo, which is untracked and should be deleted before committing.

## decision (tallyho/config.py:load_config)

[messages] values read with raw=True so literal % is kept; keys come out lowercased via configparser.

The config is parsed by configparser (INI), not TOML. Values use parser.get(..., raw=True) to avoid % interpolation. optionxform lowercases names, so 'Returns = ...' becomes key 'returns'. Check: load a file with '[messages]\nthanks = 100% fun' and confirm the value is unchanged.

## note (tallyho/config.py:Config)

Config.messages added; untested. pytest is not installed in the sandbox, so the suite was not run.

Only manually checked: [messages] parses, a missing section gives {}, and % survives. No test covers messages yet; tests/ has no test_config.py. Run pytest after installing dev deps.

## attempt (tests/test_models.py)

pytest is missing here; new cheaper_than tests were not run under pytest.

Tried python3 -m pytest, pip, and pip --user; none available in this sandbox. Verified cheaper_than with a plain script instead. Run `pytest tests/test_models.py` to confirm the three new tests pass.

## decision (tallyho/models.py:Order)

Order.heading uses 'Order <id> of <d> <Mon> <yyyy>' (e.g. '2 Jan 2026'), not ISO dates; the reviewer's test expects this.

Initially used placed_on.isoformat(), which failed the reviewer's test_1 (tests/test_first_coupon_validity.py, not in this working copy). Month names come from the module-level _MONTH_ABBREVIATIONS tuple, not strftime, to avoid locale dependence. Check: Order('o1', customer, placed_on=date(2026,1,2)).heading == 'Order o1 of 2 Jan 2026'.

## note (tests)

Full test suite not run in this environment: pytest missing, no python binary, unittest finds 0 tests.

`python` is not on PATH (use python3); `python3 -m pytest` fails with 'No module named pytest'; `python3 -m unittest discover` reports 'Ran 0 tests'. Test files exist in tests/ (conftest.py, test_models.py, ...), so install pytest and run it before relying on results.

## note (tallyho/store/scan.py:iter_records)

iter_records reads only the first page and never follows next_cursor, so products()/orders() silently miss records past page_size.

iter_records calls store.list_page once and never loops on page.next_cursor. Repository.find_products pages through list_page itself to avoid this. Left unfixed because products(), orders() and count_records all depend on it. Check: create a MemoryStore(max_page_size=2) with 3+ products and compare products() against the full list.

## decision (tallyho/text.py)

Product search ignores case and accents: fold() NFKD-decomposes, drops combining marks, then casefolds both sides.

Required by a reviewer's tests: 'cafe' must match 'Café mug' and 'CAFÉ' must match 'Cafe table'. Used by Repository.find_products in tallyho/repository.py. Covered by test_find_products_ignores_accents in tests/test_repository.py. Because matching is folded, text that folds to the same string matches too.

## note

pytest and pip are not installed in this environment; the new tests were run by calling the test functions directly.

Run them with pytest where available. Direct run: sys.path insert the repo root and tests/, import test_repository and call each test_* function. The reviewer's pytest file tests/test_first_find_customers.py is not in this working copy.
