# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

remove_product soft-archives (sets archived_on) instead of deleting, so old orders that reference the SKU still load.

Repository._order_from_record calls self.product(sku), so deleting a product record would break loading past orders. Read Repository.remove_product and Repository.product. products() hides a product once archived_on <= the `on` date (default today); product(sku) still returns archived products.

## note (tallyho/repository.py:Repository.products)

The stored field must be named `archived_on`; a reviewer's test reads that exact key. I first used `removed_on` and the test failed.

The field name is hard-coded in Repository.remove_product and in the filter inside Repository.products. product_to_record does not write it, so save_product on an archived SKU drops the field and re-lists the product. I left that as the way to reinstate a product.

## decision (tallyho/repository.py)

order_subtotal sums the unit prices stored on order lines, not current product prices, so it shows what the customer was charged. Repository.order() uses current prices.

Order.to_dict stores each line's price in minor units. _order_from_record ignores it and rebuilds lines from the current product price, so order(oid).subtotal drifts after a price change. Test: tests/test_repository.py changes the price after saving.

## note (tallyho/repository.py)

Known gaps: it looks up each line's product for the currency, so a deleted product raises. It is pre-discount and pre-tax, like Quote.subtotal.

Line records store no currency. Currency comes from the first line's product, as in Order.currency, and an empty order gives USD zero. Lines with no stored price fall back to the product's current price. Discounted totals and tax are in tallyho/pricing/quote.py, not here.

## note

pytest is not installed here and `python` is not on PATH. The new test was only run by calling the function directly, and the rest of the suite was not run.

I ran it with `PYTHONPATH=. python3 -I -c 'from tests.test_repository import *; test_order_subtotal_uses_prices_at_order_time()'`. It passed. Install pytest and run the full suite to check for regressions.

## decision (tallyho/models.py)

to_web() returns to_dict() plus item_count, with top-level keys converted to camelCase (placedOn, itemCount). The web shop's format is not documented in the repo.

The camelCase requirement came only from a reviewer's failing test, not from any repo file or doc. My first version used snake_case and failed. Nested line keys (sku, quantity, price) are single words, so only the top level is converted. If the web shop's contract changes, edit the camel() helper inside to_web().

## note (tests/test_models.py)

Nothing here has been run. pytest isn't installed and `python` is missing in this environment, and the reviewer's test file (tests/test_first_web_config.py) isn't in the repo.

The camelCase change was checked only by reading the diff against the reviewer's assertion output. Install pytest and run `python3 -m pytest -q` to confirm.

## decision (tallyho/models.py)

Loyalty bonus truncates (ROUND_DOWN) to whole minor units; it does not round half-even like Money.times.

A reviewer's tests expect truncation: on a 4500-cent subtotal, 1.33% gives 59, 0.75% gives 33 and 0.02% gives 0. A first version used Money.times (half-even) and failed those cases. Check by calling loyalty_bonus(Decimal(p)) on 2 x Money.of('22.50') for p in '10','1.33','0.75','0.02'. Expect 450, 59, 33, 0.

## note (tallyho/models.py)

Percent is not validated: negative or over-100 values are accepted. Truncation toward zero assumes the subtotal is never negative.

Order lines require a positive quantity, so subtotals are non-negative today. Add validation or revisit the rounding mode if negative subtotals or percent limits are introduced. The method has no test file of its own in the repo. The reviewer's tests were not committed here. The environment has no `python` and no pytest, so use python3 for ad hoc checks.

## decision (tallyho/cli.py)

A missing SKU exits with status 4 (EXIT_NOT_FOUND). Status 4 came from a reviewer's test, not from the repo or the original request.

I first returned 1 for a missing SKU. A reviewer's test (not in the repo) asserted 4, so I added the EXIT_NOT_FOUND constant. No other exit codes exist in the repo. Check with: python3 -m tallyho.cli --dry-run product NOPE; echo $?

## note (tallyho/cli.py:main)

The new `product` subcommand has no test in the repo and the suite was never run here. Only a manual check was done.

pytest is not installed here and the interpreter is `python3`, not `python`. I checked cmd_product by hand against MemoryStore, covering both a found SKU and a missing one. Output is `SKU name price`, for example `A1 Widget 2.50 USD`. Add a tests/ case before relying on it.

## decision (tallyho/workflow.py)

amount_due prices coupons as of order.placed_on, not today, so later-expired coupons still count. Unplaced orders raise ValidationError.

Read from the request 'what customers were promised when they ordered'. See amount_due in tallyho/workflow.py. It calls quote_order(..., today=order.placed_on).total. Check by quoting an order whose coupon expired after placed_on.

## note (tallyho/workflow.py:Workflow.pay)

pay() still prices with the payment date, so a coupon that expired between place and pay gives a different amount than amount_due. Left unchanged; not confirmed with the user.

Compare pay() (quote_order with today=on) with amount_due (today=order.placed_on) in tallyho/workflow.py. If both should agree, switch pay() to placed_on. The ledger records pay()'s quote.

## note (tallyho/workflow.py)

amount_due is untested: no test was added and the suite was never run, because python is absent and python3 has no pytest.

Install pytest, run it from the repo root, and add a test in tests/test_pricing.py covering an expired coupon and an unplaced order.

## decision (tallyho/config.py:load_config)

[messages] is read with raw=True so '%' in shop texts (e.g. '10% off') is not treated as interpolation.

See the parser.items("messages", raw=True) call in load_config. Without raw=True, configparser's BasicInterpolation raises on a bare '%'. To check, put 'promo = 10% off' under [messages] and load it.

## note (tallyho/config.py)

Message names come back lowercased because configparser's default optionxform lowercases keys. This was not changed, and nothing reads Config.messages yet.

The tax section uppercases its keys explicitly, but messages keys keep configparser's lowercase. Nobody consumes Config.messages yet (receipt output was not touched). The change was never run and has no tests; add a load_config test with a [messages] section and one without.

## decision (tallyho/models.py)

Compares prices via Money subtraction, not `<`, so mixed currencies raise CurrencyMismatch instead of silently comparing minor units.

Money is a dataclass with order=True, so `a.price < b.price` compares (minor, currency) tuples with no currency check (100 JPY < 200 USD). `(self.price - other.price).minor < 0` goes through Money._check. Check: compare a USD and a JPY product and expect CurrencyMismatch.

## note (tallyho/models.py)

No test was added and the existing suite was not run; I only checked the method by hand.

The only check was a manual python3 snippet: cheaper, dearer, equal and mixed-currency cases all behaved as expected. `python` is not on PATH here, so use `python3`. Add a unit test next to the other model tests.

## decision (tallyho/models.py)

Heading date is 'D Mon YYYY' (e.g. '2 Jan 2026'), day not zero-padded, month from a fixed English tuple (not strftime, which is locale-dependent).

The reviewer's test expects 'Order o1 of 2 Jan 2026'. Check the heading property in tallyho/models.py. Placed vs not placed is decided by placed_on being None, not by status.

## attempt (tallyho/models.py)

ISO date (2026-01-02) in the heading was tried first and rejected by the reviewer. Don't reuse the to_dict isoformat convention for customer-facing text.

to_dict and repository.py use ISO dates for storage and serialization, so that was my guess for the heading. The reviewer's test wanted a human-readable format instead.

## note (tallyho/models.py)

The final heading code was only checked by calling the property directly. The suite was not run: pytest is not installed and the reviewer's tests are not in the repo.

Use python3, since `python` is not on PATH. Install pytest before running the tests. The reviewer's test file tests/test_first_coupon_validity.py is absent from the working copy.

## decision (tallyho/repository.py)

find_products matches ignoring case and accents (cafe == CAFÉ), because the reviewer's tests required it. The task text only asked for case-insensitive.

Matching goes through the _fold helper in tallyho/repository.py. It runs NFKD, drops combining marks, then casefolds, and is applied to both the name and the search text. Plain casefold() failed the reviewer's tests. The docstring on find_products still says 'ignoring case' only and should be updated.

## note (tallyho/repository.py)

The full test suite was never run, and there is no test file for find_products in the repo. The reviewer's tests live outside the working copy.

The sandbox has no `python` binary and no pytest. I checked the four reviewer cases with a python3 script: MUG, cafe, CAFÉ and tea, using products 'Café mug', 'Blue Mug' and 'Cafe table' in a MemoryStore. All four passed. The other tests are untested after this change. Install pytest and run `python3 -m pytest` to confirm, and consider adding a test for find_products.
