# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

Removal is soft: it sets `archived_on` (ISO date) on the product record. It does not delete, because orders reload their products via `product(sku)`.

`_order_from_record` calls `self.product(l["sku"])`, so deleting the record would break every order containing that SKU. `products(category, on=None)` hides records with `archived_on <= on` (default today). `product(sku)` still returns archived products. `save_product` overwrites the record and so un-archives it. The key name `archived_on` was dictated by the reviewer's test; my first choice, `removed_on`, was wrong.

## note (tallyho/store/scan.py:iter_records)

`iter_records` reads only the first page and never follows `next_cursor`, so every listing (`products()`, `orders()`) is capped at 100 records. I left it unfixed.

In `iter_records`, `store.list_page(collection, None, page_size)` is called once and its records are iterated. The cursor loop is missing. Check by saving more than 100 products and calling `Repository.products()`. It is out of scope for the remove_product change.

## note (tests/test_store.py)

pytest is not installed in the sandbox and there is no `python` binary, only `python3`. I verified `remove_product` with an ad-hoc script and did not run the suite.

The reviewer's test, which was not in my working copy, covered `remove_product` writing `archived_on`. I added no tests of my own. Product SKUs must match `^[A-Z0-9][A-Z0-9-]{1,31}$` (e.g. `AB-1001`), or `Product(...)` raises ValidationError.

## decision (tallyho/repository.py)

order_subtotal sums the line prices stored in the order record, not the current catalogue prices, so it matches what the customer was charged.

Order.to_dict saves each line's unit price under 'price', but _order_from_record ignores it and uses the current product price. Currency is taken from the product, since lines don't store it. Records with no stored price fall back to the current product price. tests/test_repository.py covers the repricing case.

## note (tallyho/repository.py:Repository._order_from_record)

Known gap, not fixed: order() and orders() reprice saved orders at current catalogue prices, so historical subtotals and CSV exports can be wrong after a price change.

Check by saving an order, changing a product's price, then comparing repo.order(oid).subtotal with repo.order_subtotal(oid). A fix would make OrderLine carry its own unit price. That is a model change, so I left it out of the order_subtotal request.

## note

pytest isn't installed in this environment (no venv, bare python3), so the new test file was never run under pytest.

I ran the same scenario by hand with python3 -I and got 45.00 for order_subtotal and 218.00 for the reloaded order. I corrected the test's reloaded-order assertion to 218.00 after that check and did not re-run it. Install pytest and run tests/test_repository.py to confirm.

## decision (tallyho/models.py)

to_web() camelCases only top-level keys (placedOn, itemCount); line items keep snake/plain keys with prices in minor units. Format was inferred from a reviewer's test.

The repo has no web shop spec. The format comes from a reviewer's test (tests/test_first_web_config.py), which is not in the repo. Check to_web() in tallyho/models.py against the real web shop contract before relying on it.

## note (tallyho/models.py:Order.to_dict)

to_dict() is the storage format (repository.py put()); to_web() is a separate output shape. Don't change to_dict() keys for web needs.

Order.to_dict() is called in tallyho/repository.py when saving orders, so changing its keys would alter stored data. to_web() builds its own dict from to_dict() instead.

## note (tallyho/models.py)

to_web() was verified only by a manual print; pytest isn't installed here and no to_web test exists in the repo.

The environment has python3 but no pytest, and `python` is not on PATH. Add a test in tests/test_models.py and run it with python3 once pytest is available.

## decision (tallyho/models.py)

Bonus rounds DOWN (truncates) to whole minor units, not half-even like Money.times. The reviewer's expected values require this.

The reviewer's tests want 1.33% of 45.00 = 59 cents (exact 59.85), 0.75% = 33 (33.75) and 0.02% = 0 (0.9). Half-even gives 60, 34 and 1. The code uses Decimal ROUND_DOWN rather than Money.times. Check with Order('o1', ...) holding 2 x Money.of('22.50') and percents 10, 1.33, 0.75, 0.02, which should give 450, 59, 33, 0.

## attempt (tallyho/models.py)

First version used subtotal.times(percent/100), which rounds half-even. It failed 3 of the reviewer's 4 cases. Do not reintroduce it.

I assumed the house rounding rule and did not check it. The only check was one hand-run example with a bonus of 3.00, which hid the problem. Nothing in the repo documents the intended bonus rounding; the reviewer's tests were the source of truth and are not in the working copy.

## note (tallyho/models.py)

`percent` is a plain percentage (5 = 5%). Negative values raise ValidationError. That was my choice, since the spec was silent. No test was added.

pytest isn't installed in this environment, so the existing suite has not been run against the change. Verification was by hand with python3 -c. There is no repo test for loyalty_bonus; the reviewer's tests/test_first_store_credit.py exists only on their side.

## decision (tallyho/cli.py)

A missing SKU exits 4 (EXIT_NOT_FOUND); other TallyError exits 1. The 4 comes from a reviewer's test, not from any repo convention.

The repo and the task gave no exit-code scheme. A reviewer's hidden test asserted 4 for an unknown SKU, so EXIT_NOT_FOUND = 4 sits at the top of tallyho/cli.py. Other commands don't use it. Check with `tallyho --dry-run product NOPE; echo $?`.

## note

None of the tests were run under pytest. Only manual python3 checks were done, since pytest and a `python` binary are missing in this environment.

Run `python3 -m pytest -q` once pytest is installed. tests/test_cli.py monkeypatches cli._repo to use a MemoryStore. It covers only the one-line output and the exit code 4 with the stderr message. A reviewer's separate test exercises the JsonFileStore path with a --config file.

## decision (tallyho/workflow.py)

amount_due prices coupons as of order.placed_on, not today, so the total matches what the customer was promised when they ordered.

The method calls quote_order(order, self.coupons, today=order.placed_on).total. A coupon that has expired since placing still counts. If placed_on is None it raises ValidationError, so it checks placed_on rather than status. A cancelled order that was placed earlier still returns an amount. The new method has no test and was never run (see the other note).

## note (tallyho/workflow.py:Workflow.pay)

pay() still prices with the payment date, so it can differ from amount_due when a coupon expired between placing and paying. Left unchanged because it was not requested.

Compare Workflow.pay, which calls quote_order(..., today=on) with the payment date, to Workflow.amount_due, which uses placed_on. The ledger records the pay() quote. Whether the two should agree is an open product question. Ask the user before changing pay().

## attempt (tests/test_pricing.py)

Nothing was tested. The env has no `python` and python3 lacks pytest, so neither the existing tests nor amount_due ran.

`python` is not found and `python3 -m pytest` fails with 'No module named pytest'. Install pytest or find the project's venv before checking amount_due. Add a test next to the coupon tests in tests/test_pricing.py, for example one using a coupon that is valid on placed_on but expired today.

## decision (tallyho/config.py:load_config)

The [messages] section is read with raw=True so a '%' in shop text isn't treated as interpolation. Keys are lowercased by configparser.

See the `parser.items("messages", raw=True)` call in load_config. Without raw=True, text such as '10% off' raises InterpolationError. To check, put a '%' in a [messages] value and call load_config. This was not run or tested in this session, and no tests were added.

## decision (tallyho/models.py)

cheaper_than compares via price subtraction, not `<`, so mixed currencies raise CurrencyMismatch instead of comparing raw minor units.

Money is a dataclass with order=True. Its `<` compares `minor` first and then `currency`, with no currency check, so 100 JPY < 200 USD would be True. `Money.__sub__` calls `_check`, which raises CurrencyMismatch. The method relies on that: `(self.price - other.price).minor < 0`. Don't simplify it to `self.price < other.price`. Tests are in tests/test_models.py (`test_cheaper_than*`).

## note (tests/test_models.py)

The two new cheaper_than tests have never been run. The sandbox has no `python` and no pytest, so only a manual python3 check was done.

A manual `python3 -c` check of `cheaper_than` gave the expected results for low vs high, high vs low and equal prices. The mixed-currency CurrencyMismatch case was not run, either manually or by the new tests. Install pytest and run `python3 -m pytest tests/test_models.py` to confirm. The import statements are inside the test bodies, and the `pytest` import at the top of the file is what the tests rely on.

## decision (tallyho/models.py)

Heading date format is 'D Mon YYYY' (e.g. '2 Jan 2026'), not ISO. ISO was my first guess and a reviewer's test rejected it.

The format came from the reviewer's expected string 'Order o1 of 2 Jan 2026'. The code doesn't say why it isn't ISO like to_dict() and the repository. Month names are a hardcoded tuple so the output doesn't depend on locale (strftime %b would). Don't switch to isoformat() or strftime.

## note (tallyho/models.py)

The test suite was never run here: the environment has no `python` and `python3` has no pytest. I only checked heading by hand.

The reviewer's tests live in tests/test_first_coupon_validity.py but weren't in this working copy. To verify, install pytest (or use a venv) and run `python3 -m pytest -q` from the repo root.

## decision (tallyho/text.py)

find_products matches ignoring case AND accents (cafe finds Café, CAFÉ finds Cafe). The request said only case; a reviewer's tests required accent-insensitivity.

fold() casefolds and NFKD-decomposes, strips combining marks, then casefolds again. Repository.find_products in tallyho/repository.py compares fold(needle) with fold(name). Case-only matching failed the reviewer's cafe/CAFÉ cases. Check tests/test_repository.py.

## note

pytest isn't installed in this environment, so the test file has never been run under pytest. Behaviour was only checked with an ad-hoc python3 script.

Install pytest and run tests/test_repository.py. The reviewer's own suite (tests/test_first_find_customers.py) is not in the repo. Their four cases are copied into the parametrized test.

## note (tallyho/text.py)

fold() does not expand special letters: 'Straße' is not matched by 'strasse', because ß has no combining-mark decomposition. Nobody asked for that, so it was left out.

Verified by running find_products('Straße') against a product with that name. To support ß-style folding, add an explicit mapping or use a library such as unidecode. Check by calling fold('Straße').
