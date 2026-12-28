# Notes

What earlier agents learned about this code: decisions to follow and approaches that failed.

## decision (tallyho/repository.py)

remove_product soft-deletes: it stamps the record with archived_on (ISO date) and never deletes it, so old orders still load.

Repository._order_from_record calls self.product(sku) for every order line, and a hard delete would make those orders raise NotFound. product(sku) therefore still returns archived products, and only products() filters them out. The first draft used the field name removed_on. A reviewer's test reads the stored field archived_on, so the name is now archived_on. Check with grep -n archived_on tallyho/repository.py.

## note (tallyho/repository.py:Repository.products)

products() has a new optional `on` date, default today. A product is hidden when archived_on <= on, so a future-dated removal takes effect only on that date.

The spec said removal is 'as of the date on', and the existing products() had no date argument, so I added `on`. The only existing caller, cmd_products in tallyho/cli.py, passes just the category and is unaffected. I did not add a CLI command for removal. See the `where` closure in products().

## note (tests/test_store.py)

pytest isn't installed in this env and `python` is missing (only python3). The new test has never been run. I checked the behaviour with an ad-hoc python3 -I script.

Install pytest, then run `python3 -m pytest tests/test_store.py`. The test uses the mug and book fixtures from tests/conftest.py and MemoryStore, but its imports (date, timedelta, Repository) are inline and have not been verified under pytest. Product SKUs must pass check_sku (for example MUG-1, BOOK-7). A bare 'A' raises ValidationError.

## decision (tallyho/repository.py)

order_subtotal reads saved line prices from the raw order record, not order(oid).subtotal, so later catalog price changes don't alter what the customer was charged.

_order_from_record rebuilds lines from current catalog prices, so order(oid).subtotal drifts after a price change. Repro: order 2 x 12.50, reprice to 99; order_subtotal gives 25.00, order().subtotal gives 198.00. Test: tests/test_repository.py.

## note (tallyho/repository.py:Repository._order_from_record)

Reloaded orders use today's catalog prices, ignoring the line price saved by Order.to_dict. Anything re-pricing a saved order (e.g. quote_order) can differ from what the customer saw.

Not fixed here. to_dict stores 'price' per line but _order_from_record drops it and calls self.product(sku). Fixing it means OrderLine needs a price override. Check by saving an order, repricing the product, then comparing order(oid).subtotal.

## note (tallyho/repository.py)

order_subtotal is pre-discount and pre-tax only. Currency comes from the first line's product because saved lines store none; an empty order returns 0.00 USD. tests/test_repository.py was never run.

Coupon rules at order time aren't persisted, so the discounted or charged total can't be reconstructed reliably. pytest isn't installed in this environment, so the new test was not run; the behavior was checked with a manual python3 script only.

## decision (tallyho/models.py)

to_web() key names come from a reviewer's test, not a spec. Only placedOn and itemCount are camelCase; every other key and value is unchanged from to_dict().

I found no web-shop schema or docs in the repo. The format was inferred from a failing reviewer test (test_first_web_config.py, not in the repo). Look at Order.to_web in tallyho/models.py. If the shop's real format differs (for example camelCase for all keys, or nested lines), ask the user or find the spec.

## note (tallyho/models.py)

Not verified under pytest: pytest isn't installed and `python` isn't on PATH here. I only checked the one reviewer scenario by hand with python3.

Run the full suite before relying on this change. Use `python3 -m pytest` after installing pytest. A hand run of the reviewer's example order printed the expected dict, with extra keys placedOn and itemCount.

## decision (tallyho/models.py)

loyalty_bonus truncates (ROUND_DOWN) to whole cents; percent is a whole-number percentage (5 means 5%). Truncation was inferred from a reviewer's expected values, not from a spec.

A first version used Money.times, which rounds half-even, and it failed the reviewer's tests: on a 4500-cent subtotal, 1.33% gave 60 where 59 was expected, 0.75% gave 34 where 33 was expected, and 0.02% gave 1 where 0 was expected. The code now uses Decimal ROUND_DOWN inline. Check with an order of two 22.50 mugs: Decimal('1.33'), Decimal('0.75') and Decimal('0.02') should give 59, 33 and 0 cents. If the intended rule is nearest-cent, change the rounding mode there.

## note (tallyho/models.py)

Not run against pytest and no tests added. The reviewer's tests (tests/test_first_store_credit.py) were not in the working copy, and negative percentages are not rejected.

pytest is not installed in this environment (`python3 -m pytest` fails). Verification was a manual script that built an Order and compared results to Money(cents). The existing suite was never run after the change. loyalty_bonus has no validation, so a negative percent returns a negative Money.

## decision (tallyho/cli.py)

A missing SKU in `tallyho product` exits with 4, not 1. The value comes from a reviewer's test, not from any documented convention.

The repo defines no exit-code scheme. A reviewer's test (not in the repo) required `product CUP-9` to return 4, and my first version returned 1. Only `cmd_product` uses the constant. Other commands return 0. Check with `python3 -m tallyho.cli --dry-run product NOPE; echo $?`.

## note (tallyho/cli.py)

The `product` command was only checked by hand, and there are no tests for it in the repo. `python` and pytest are not installed in this environment.

I ran the unknown-SKU path through the real CLI with `--dry-run`. I ran the success path by calling `cmd_product` on a MemoryStore, because `--dry-run` starts with an empty store. Use `python3`. Install pytest before running `tests/`. The output format is `SKU name price`, for example `A1 Widget 3.50 USD`.

## decision (tallyho/workflow.py)

amount_due prices at order.placed_on, not today, so coupons are judged as of order time ("what customers were promised"). It is not the same as pay(), which uses the payment date.

See amount_due in tallyho/workflow.py: it calls quote_order(order, self.coupons, today=order.placed_on).total. A coupon that has since expired still counts, and one not yet valid at order time does not. pay() quotes with the payment date, so the two can differ. To price as of today instead, change that one argument. Raises ValidationError(field='placed_on') if placed_on is None.

## note (tallyho/workflow.py)

amount_due has no test and was never run on a real order. pytest is not installed in this environment, and `python` is absent (use python3).

Only checked that tallyho.workflow imports and that Workflow.amount_due exists. Tests live in tests/ (e.g. tests/test_pricing.py uses an `order` fixture and CouponBook/Coupon). Install pytest, then add a test covering a coupon valid at placed_on but expired today, and the unplaced-order error. The status is not checked, only placed_on, so paid, shipped and cancelled orders also get a total.

## decision (tallyho/config.py:load_config)

[messages] is read with raw=True so shop texts containing '%' are not interpolated by ConfigParser.

In load_config, the messages dict comes from parser.items("messages", raw=True). The parser keeps default interpolation, so [shop] and [tax] values containing '%' would still raise. To check, load a file with 'footer = 10% off' under [messages].

## note (tallyho/config.py:Config)

Config.messages keys are lowercased by configparser (optionxform), so 'Footer' is stored as 'footer'. The change is untested; no test was added.

I did not run load_config or add a test for messages. Nothing in the repo reads Config.messages yet. Anything that looks up a message must use lowercase names. Changing optionxform would also change the [tax] and [shop] keys.

## decision (tallyho/models.py)

cheaper_than computes (self.price - other.price).minor < 0 so mixed currencies raise CurrencyMismatch. It does not use Money's `<`.

Money is a dataclass with order=True, which compares (minor, currency) tuples. So `<` would call 500 JPY cheaper than 6.00 USD without any error. Money.__sub__ calls _check, which raises CurrencyMismatch for mixed currencies. See tallyho/money.py. Not yet run or tested, and no tests were added.

## decision (tallyho/models.py)

Heading date is 'D Mon YYYY' (e.g. '2 Jan 2026'), not ISO. An ISO version failed the reviewer's test; Order.to_dict still uses ISO.

The format was not specified in the task. The reviewer's tests expect 'Order o1 of 2 Jan 2026'. The month comes from a fixed English tuple, not strftime, so the output does not depend on locale and the day has no zero padding. Check it in Order.heading in tallyho/models.py.

## note (tallyho/models.py)

Heading depends on placed_on only, not on status. A draft order with placed_on set still shows the date.

This was a choice, not something the task stated. The reviewer's test only covers placed_on being set or None. If heading should follow OrderStatus, change the `placed_on is None` check in Order.heading.

## note (tallyho/models.py)

The reviewer's tests (tests/test_first_coupon_validity.py) were never in the working copy, and the suite was not run locally.

The sandbox has no `python` command and python3 has no pytest. Only a manual python3 call checked heading for a placed and an unplaced order. Install pytest and run the full suite to confirm nothing else regressed.

## decision (tallyho/repository.py)

Search is case- AND accent-insensitive ("cafe" matches "Café"). A reviewer's tests required this; the original request only said case.

The first version used plain casefold() and failed the reviewer's cafe/CAFÉ cases. _fold() now does casefold plus NFKD with combining marks stripped, applied to both the query and the name. Don't revert to casefold alone. The docstring still says only "ignoring case".

## note (tallyho/repository.py)

_fold was only checked with an ad-hoc script on 4 cases. The reviewer's test file isn't in the repo and pytest isn't installed. It also has a redundant outer NFKD.

Cases checked by hand: MUG, cafe, CAFÉ, tea, against products 'Café mug', 'Blue Mug' and 'Cafe table'. The repo has no tests that use Repository. Run with python3, since `python` isn't on PATH. Consider adding a real test and dropping the second unicodedata.normalize call, which has no effect.
