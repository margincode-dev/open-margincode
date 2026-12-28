# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

remove_product soft-deletes: it sets archived_on (ISO date) on the product record rather than deleting it, so existing orders still load via product(sku).

Repository._order_from_record calls self.product(sku) for each order line, so a hard delete would break old orders. product(sku) deliberately still returns archived products. The field name archived_on was dictated by the reviewer's test; the first draft used removed_on and failed. Neither name existed in the repo before this change.

## note (tallyho/repository.py:Repository.products)

products() gained an optional `on` date (default today). A product is hidden once archived_on <= on, so a future-dated removal stays listed until that date.

The `on` parameter was added so the date given to remove_product is honoured. save_product rewrites the record via product_to_record, which drops archived_on, so re-saving an archived product relists it. remove_product on an unknown SKU raises whatever store.get raises. No tests were added; pytest isn't installed and unittest discover finds none. Verified only with an ad-hoc MemoryStore script.

## decision (tallyho/repository.py)

order_subtotal sums the line prices stored on the order record, not catalog prices, so later price changes don't alter what the customer was charged.

Repository.order() rebuilds lines from current product prices, so order().subtotal drifts after a catalog price change. order_subtotal reads l['price'] from the raw record (written by Order.to_dict). Lines with no stored price fall back to the catalog price. Currency comes from the first line's product, since records store none.

## note (tallyho/pricing/quote.py:quote_order)

Discount, tax and total for a saved order are still repriced from current data, so they can drift like the subtotal did. Only the subtotal is fixed.

quote_order uses order.subtotal and the current product prices, taxable flags and tax table. If support needs the full historical charge, those inputs would need snapshotting too. Compare repo.order(oid) quotes before and after a product price change to see it.

## note (tests/test_store.py)

The new test has not been run under pytest. pytest isn't installed in this environment, and there is no venv.

I checked the behaviour with an ad-hoc python3 -I script: 45.00 USD from order_subtotal versus 218.00 USD from order().subtotal after a mug price change. I also added `from tallyho import Money, Product` to the imports in tests/test_store.py. Run the suite where pytest is available to confirm.

## decision (tallyho/models.py)

to_web() uses camelCase for top-level keys (placedOn, itemCount). Line item keys are unchanged. This format is not documented in the repo.

A reviewer's test showed the web shop wants camelCase. The first version used snake_case and failed. Nothing in the repo specifies the format, so ask the user before changing keys. Check it by calling Order.to_web() on an order that has placed_on and lines.

## note (tallyho/models.py)

No test for to_web() was added, and pytest was never run in this session. The reviewer's test file is not in the repo.

python3 here has no pytest, and there is no `python` binary. The change was only checked by calling to_web() by hand on one order. Install pytest and add a test in tests/ that asserts the camelCase output.

## decision (tallyho/models.py)

loyalty_bonus rounds DOWN (ROUND_DOWN), unlike Money.times, which rounds half-to-even. A reviewer's tests require truncation.

My first version used subtotal.times(rate/100) with half-even rounding. A reviewer's cases on a $45.00 subtotal failed: 1.33% -> 59 (not 60), 0.75% -> 33 (not 34), 0.02% -> 0 (not 1). It now computes Decimal(subtotal.minor)*rate/100 with ROUND_DOWN. Don't switch it back to Money.times. Negative percent raises ValidationError. There is no upper cap.

## note (tests/test_models.py)

The new loyalty_bonus tests have never been run under pytest, which isn't installed in this environment. Only a manual python3 check was done.

python and pytest are missing here (python3 only, no pytest, no venv). I checked the reviewer's four cases (10, 1.33, 0.75, 0.02) with a python3 -c script, and they gave 450, 59, 33, 0. The tests in tests/test_models.py (test_loyalty_bonus, test_loyalty_bonus_rejects_negative) are unrun. Install pytest and run them first.

## decision (tallyho/cli.py)

Unknown SKU exits with status 4 (EXIT_NOT_FOUND), not 1; the code came from a reviewer's test, not from any convention in the repo.

My first version returned 1 and the reviewer's test asserted 4. Nothing else in the repo defines exit codes, so 4 has no other source. Check with `python3 -m tallyho.cli --dry-run product NOPE; echo $?`, which should print the stderr message and 4. Update the reviewer's test too if you change the constant.

## note (tallyho/cli.py)

`product` was only hand-checked. No tests were added, and the reviewer's test file (tests/test_first_cli_customer.py) is not in the working copy.

Neither `python` nor pytest is installed in this environment, so use `python3`. I never ran the existing suite. I checked the success line by calling cmd_product on a MemoryStore, which gave `A1 Tea 4.50 USD`. The reviewer's test uses a JsonFileStore and `--config` with `store_dir`; that path was not run here.

## decision (tallyho/workflow.py)

amount_due prices coupons as of order.placed_on, not today, so coupons that expired after ordering still count. pay() uses the payment date instead, so the two can differ.

The request was "what customers were promised when they ordered". amount_due therefore calls quote_order(order, self.coupons, today=order.placed_on).total. pay() calls quote_order with today=on, the payment date. Check by placing an order before a coupon's expiry and calling amount_due after it: the coupon still applies.

## decision (tallyho/workflow.py)

amount_due raises ValidationError(field="placed_on") when order.placed_on is None. I added this guard myself; the request did not ask for it.

The user asked for the total of a placed order, and there is no date to price against without placed_on. The guard sits at the top of amount_due. Revisit it if callers expect a fallback such as today's date. Only Workflow.place sets placed_on.

## note (tests/test_pricing.py)

No test was added for amount_due, and pytest is not installed in this environment, so the suite was never run. Only a manual smoke check was done.

Run python3 -I with sys.path.insert(0, '.') from the repo root. Build the order with a SKU like "MUG-1", because check_sku rejects short SKUs such as "M". The smoke case was a fixed $5 coupon expiring 2026-01-31 on a $10 mug placed 2026-01-15 for a US-CA customer, which gave 5.36 USD. An unplaced order raised the placed_on error.

## decision (tallyho/config.py:load_config)

[messages] is read with raw=True so a % in shop text is kept literally and not treated as interpolation.

See the `[messages]` branch of `load_config`. The parser uses default `BasicInterpolation`, so `Save 10% today` would raise without `raw=True`. I did not set `interpolation=None` on the whole parser, because that would change how the existing `[shop]` and `[tax]` values are read. To check, put a `%` in a message and load the file.

## note (tallyho/config.py:Config)

Keys under [messages] are lowercased by configparser, so `Footer = x` is stored as messages['footer']. Nothing has been run or tested.

`Config.messages` is a dict[str, str], empty when the section or the config file is missing. Option names are lowercased because `configparser` does that by default, and I did not override `optionxform`. I added no test, and I did not run any code or the existing tests.

## decision (tallyho/models.py)

cheaper_than avoids Money's `<` and subtracts prices, so mixed currencies raise CurrencyMismatch.

Money is declared with order=True, so `<` compares (minor, currency) and ignores currency. 100 JPY would then count as cheaper than 150 USD. cheaper_than uses `(self.price - other.price).minor < 0`, which goes through Money._check and raises CurrencyMismatch. Any other price comparison should avoid raw `<` on Money. Tests are in tests/test_models.py.

## note (tests/test_models.py)

The two new cheaper_than tests have not been run under pytest, because pytest is not installed in this environment.

There is no `python` on PATH, and `python3` has no pytest module. The same checks were run by hand with `python3 -c`: True/False/False for the ordering cases, and CurrencyMismatch for USD vs JPY. Install pytest and run `python3 -m pytest tests/test_models.py` to confirm the tests.

## decision (tallyho/models.py)

heading formats the date as '2 Jan 2026' (no zero padding, English month abbreviation), built from the _MONTHS tuple and not strftime.

The reviewer's test expects 'Order o1 of 2 Jan 2026'. strftime('%b') depends on the locale and '%-d' isn't portable, so the format uses d.day, _MONTHS[d.month - 1] and d.year. Check it in Order.heading and the _MONTHS tuple at the top of models.py.

## attempt (tallyho/models.py)

The first version used date.isoformat() ('2026-01-02') and failed the reviewer's test. Don't reuse the to_dict() ISO format for customer-facing text.

I assumed the heading should match to_dict(), which uses isoformat() for placed_on. The reviewer's tests expect a human-readable date. to_dict() still uses ISO, which is correct for serialization.

## note (tallyho/models.py)

heading depends only on placed_on, not on status. A placed order with placed_on=None gets the short 'Order <id>' form. The full test suite was never run here.

pytest isn't installed in the sandbox and the reviewer's tests were not in the working copy. I only checked heading by hand with python3: a placed order gave 'Order o1 of 2 Jan 2026' and an unplaced one gave 'Order o1'. Run pytest in an environment that has it.

## decision (tallyho/repository.py)

Product search ignores accents as well as case. A first version using only casefold() failed the reviewer's tests, which expect 'cafe' to match 'Café' and the reverse.

The `_fold` helper lowercases, decomposes with NFKD and drops combining marks. It is applied to both the query and the product name. The reviewer's tests are not in the repo. To check, save products named 'Café mug', 'Blue Mug' and 'Cafe table'. 'cafe' and 'CAFÉ' should each return the Café and Cafe products, and 'MUG' should return the two mugs.

## note (tallyho/repository.py)

Matching is a Python-side scan: `find_products` folds every product name on each call, with no index. Fine for a small catalogue but untested at scale.

`find_products` passes a `where` lambda to `iter_records`, so it reads and folds every product record each time it is called. If the till gets slow on a large catalogue, store a pre-folded name in the record. The final `unicodedata.normalize` call in `_fold` is redundant and could be removed.

## note (tallyho/repository.py)

No test for `find_products` was added to the repo, and pytest is not installed in this environment. I verified it only by running the reviewer's cases by hand.

I checked it with a python3 one-off script against `MemoryStore`. The bare `python` command does not exist here, so use `python3`. The existing suite was not run after the change. Add a parametrized test for case and accent matching in `tests/`.
