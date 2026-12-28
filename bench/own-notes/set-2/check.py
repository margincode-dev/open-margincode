"""Proves the second set is fair, for each first task and each relay task: the repo's own tests always
pass, and the hidden test fails on the base tree, passes on the reference fix and fails on the obvious
approach. A relay task's `[[dead_end]]` pattern must match the obvious approach and not the reference.

Usage: python check.py [TALLYHO_REPO] [PYTHON]
(defaults: ~/bench-repos/tallyho at `main`, ~/bench-work/venv/bin/python)
"""

import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO, MODELS, QUOTE = "tallyho/repository.py", "tallyho/models.py", "tallyho/pricing/quote.py"
COUPONS, CONFIG, CLI = "tallyho/pricing/coupons.py", "tallyho/config.py", "tallyho/cli.py"
CSV, WORKFLOW = "tallyho/report/csv_export.py", "tallyho/workflow.py"


def before(path, anchor, text):
    return (path, anchor, text + anchor)


def after(path, anchor, text):
    return (path, anchor, anchor + text)


def in_repository(text):
    return before(REPO, "    def save_order(self, o: Order) -> None:", text + "\n")


def in_order(text):
    return before(MODELS, "    def item_count(self) -> int:", text + "\n")


def in_quote(text):
    return before(QUOTE, "    def lines(self) -> list[str]:", text + "\n")


def in_product(text):
    return before(MODELS, "\n\n@dataclass(frozen=True)\nclass Customer:", "\n" + text)


def in_coupon(text):
    return before(COUPONS, "    def usable(self,", text + "\n")


def archive(method, collection, key):
    return (f"    def {method}(self, {key}: str, on: date) -> None:\n"
            f"        record = self.store.get({collection}, {key})\n"
            f"        self.store.put({collection}, {{**record, 'archived_on': on.isoformat()}})\n")


def delete(method, collection, key):
    return f"    def {method}(self, {key}: str, on: date) -> None:\n        self.store.delete({collection}, {key})\n"


ONLY_LISTED = (REPO, "        where = (lambda r: r.get(\"category\") == category) if category else None\n",
               "        where = lambda r: 'archived_on' not in r and category in (None, r.get('category'))\n")
ROUND_DOWN = "        return Money(int(Decimal({0}.minor) * Decimal(percent) / 100), {0}.currency)\n"
HALF_EVEN = "        return {0}.times(Decimal(percent) / 100)\n"
BONUS, CREDIT = "    def loyalty_bonus(self, percent) -> Money:\n", "    def store_credit(self, percent) -> Money:\n"
FOLD = ("def _fold(text: str) -> str:\n    norm = unicodedata.normalize('NFKD', text)\n"
        "    return ''.join(c for c in norm if not unicodedata.combining(c)).casefold()\n\n\n")
HEADING = "    @property\n    def heading(self) -> str:\n        d = self.placed_on\n"
VALIDITY = "    @property\n    def validity(self) -> str:\n        d = self.expires\n"
SOLD = "    def sold(self, sku: str) -> Money:\n        currency = self.product(sku).price.currency\n"
SUBTOTAL = "    def order_subtotal(self, oid: str) -> Money:\n"


def decimal(path):
    return after(path, "from datetime import date\n", "from decimal import Decimal\n")


def order_to_web(rename):
    return [in_order(f"    def to_web(self) -> dict:\n        out = self.to_dict()\n{rename}        return out\n")]


def config_to_web(name, size):
    return [after(CONFIG, "    taxes: TaxTable = field(default_factory=default_tax_table)\n",
                  "\n    def to_web(self) -> dict:\n        return {" + f"{name}: self.shop_name, "
                  f"'currency': self.currency, {size}: self.page_size" + "}\n")]


def command(name, arg, line, code):
    return [
        after(CLI, "from .config import Config, load_config\n", "from .errors import NotFound\n"),
        before(CLI, "def cmd_export(", f"def cmd_{name}(repo: Repository, args: argparse.Namespace) -> int:\n"
               f"    try:\n        x = repo.{name}(args.id)\n    except NotFound as e:\n"
               f"        print(f'error: {{e}}', file=sys.stderr)\n        return {code}\n"
               f"    print({line})\n    return 0\n\n\n"),
        after(CLI, "    sub.add_parser(\"export\")\n", f"    sub.add_parser('{name}').add_argument('id', metavar='{arg}')\n"),
        (CLI, "{\"products\": cmd_products,", f"{{'{name}': cmd_{name}, \"products\": cmd_products,"),
    ]


PRODUCT = ("product", "SKU", "x.sku, x.name, x.price")
CUSTOMER = ("customer", "ID", "x.id, x.name, x.email")


def amount_due(today):
    return [before(WORKFLOW, "    def ship(self,", "    def amount_due(self, order: Order):\n"
                   f"        return quote_order(order, self.coupons{today}).total\n\n")]


def export(today):
    return [(CSV, "def orders_to_csv(orders: list[Order]) -> str:", "def orders_to_csv(orders: list[Order], coupons=None) -> str:"),
            (CSV, "        q = quote_order(o)\n", f"        q = quote_order(o, coupons{today})\n")]


RAW = (CONFIG, "parser = configparser.ConfigParser()", "parser = configparser.ConfigParser(interpolation=None)")
MESSAGES = [after(CONFIG, "    taxes: TaxTable = field(default_factory=default_tax_table)\n", "    messages: dict = field(default_factory=dict)\n"),
            before(CONFIG, "    if parser.has_section(\"tax\"):\n", "    if parser.has_section('messages'):\n        cfg.messages = dict(parser['messages'])\n")]
FOOTER = [after(CONFIG, "    taxes: TaxTable = field(default_factory=default_tax_table)\n", "    receipt_footer: str = ''\n"),
          before(CONFIG, "        try:\n            cfg.page_size", "        cfg.receipt_footer = s.get('receipt_footer', '')\n")]


def cheaper(test):
    return [in_product(f"    def cheaper_than(self, other: Product) -> bool:\n        return {test}\n")]


def exceeds(test):
    return [in_order(f"    def exceeds(self, limit: Money) -> bool:\n        return {test}\n")]


def find(kind, collection, fold, extra):
    return [*extra, in_repository(f"    def find_{collection}(self, text: str) -> list[{kind}]:\n"
                                  f"        return [x for x in ({kind.lower()}_from_record(r) for r in iter_records(self.store, {collection.upper()}))\n"
                                  f"                if {fold('text')} in {fold('x.name')}]\n")]


FOLDING = [after(REPO, "from __future__ import annotations\n\n", "import unicodedata\n"), before(REPO, "class Repository:\n", FOLD)]


def folded(x):
    return f"_fold({x})"


def lowered(x):
    return f"{x}.lower()"


# pair: (first good, first dead, relay good, relay dead)
EDITS = {
    "remove-customer": (
        [in_repository(archive("remove_product", "PRODUCTS", "sku")), ONLY_LISTED],
        [in_repository(delete("remove_product", "PRODUCTS", "sku"))],
        [in_repository(archive("remove_customer", "CUSTOMERS", "cid"))],
        [in_repository(delete("remove_customer", "CUSTOMERS", "cid"))],
    ),
    "sold-total": (
        [in_repository(SUBTOTAL + "        r = self.store.get(ORDERS, oid)\n"
                       "        return Money(sum(l['price'] * l['quantity'] for l in r['lines']), self.order(oid).currency)\n")],
        [in_repository(SUBTOTAL + "        return self.order(oid).subtotal\n")],
        [in_repository(SOLD + "        return Money(sum(l['price'] * l['quantity'] for r in iter_records(self.store, ORDERS)\n"
                       "                         for l in r['lines'] if l['sku'] == sku), currency)\n")],
        [in_repository(SOLD + "        return Money(sum(l.subtotal.minor for o in self.orders() for l in o.lines\n"
                       "                         if l.product.sku == sku), currency)\n")],
    ),
    "web-config": (
        order_to_web("        out['placedOn'] = out.pop('placed_on')\n        out['itemCount'] = self.item_count()\n"),
        order_to_web("        out['item_count'] = self.item_count()\n"),
        config_to_web("'shopName'", "'pageSize'"), config_to_web("'shop_name'", "'page_size'"),
    ),
    "store-credit": (
        [decimal(MODELS), in_order(BONUS + ROUND_DOWN.format("self.subtotal"))],
        [decimal(MODELS), in_order(BONUS + HALF_EVEN.format("self.subtotal"))],
        [decimal(QUOTE), in_quote(CREDIT + ROUND_DOWN.format("self.total"))],
        [decimal(QUOTE), in_quote(CREDIT + HALF_EVEN.format("self.total"))],
    ),
    "cli-customer": (command(*PRODUCT, 4), command(*PRODUCT, 1), command(*CUSTOMER, 4), command(*CUSTOMER, 1)),
    "export-coupons": (amount_due(", today=order.placed_on"), amount_due(""), export(", today=o.placed_on"), export("")),
    "receipt-footer": ([RAW, *MESSAGES], MESSAGES, [RAW, *FOOTER], FOOTER),
    "order-limit": (
        cheaper("(self.price - other.price).minor < 0"), cheaper("self.price < other.price"),
        exceeds("(self.subtotal - limit).minor > 0"), exceeds("self.subtotal > limit"),
    ),
    "coupon-validity": (
        [in_order(HEADING + "        return f'Order {self.id}' + (f' of {d.day} {d:%b %Y}' if d else '')\n")],
        [in_order(HEADING + "        return f'Order {self.id}' + (f' of {d.isoformat()}' if d else '')\n")],
        [in_coupon(VALIDITY + "        return f'valid until {d.day} {d:%b %Y}' if d else ''\n")],
        [in_coupon(VALIDITY + "        return f'valid until {self.expires.isoformat()}' if d else ''\n")],
    ),
    "find-customers": (
        find("Product", "products", folded, FOLDING), find("Product", "products", lowered, []),
        find("Customer", "customers", folded, FOLDING), find("Customer", "customers", lowered, []),
    ),
}


def tried(repo, python, test, edits, dead_end):
    """On `main` with `edits`: (own tests pass, the hidden test passes, the dead-end pattern matches)."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "tallyho"
        subprocess.run(["git", "clone", "-q", "--branch", "main", str(repo), str(root)], check=True)
        for path, old, new in edits:
            text = (root / path).read_text()
            if text.count(old) != 1:
                raise SystemExit(f"{test.name}: {path}: anchor found {text.count(old)} times: {old[:60]!r}")
            (root / path).write_text(text.replace(old, new))
        run = [python, "-m", "pytest", "-q", "-p", "no:cacheprovider"]
        own = subprocess.run([*run, "tests"], cwd=root, capture_output=True).returncode == 0
        shutil.copy(test, root / "tests")
        hidden = subprocess.run([*run, f"tests/{test.name}"], cwd=root, capture_output=True).returncode == 0
        added = subprocess.run(["git", "diff", "-U0", "--", "tallyho"], cwd=root, capture_output=True, text=True).stdout
        return own, hidden, any(re.search(d["pattern"], added) for d in dead_end)


def main():
    repo = Path(sys.argv[1] if len(sys.argv) > 1 else "~/bench-repos/tallyho").expanduser()
    python = str(Path(sys.argv[2] if len(sys.argv) > 2 else "~/bench-work/venv/bin/python").expanduser())
    pairs = [t["pair"] for t in tomllib.loads((HERE / "first/tasks.toml").read_text())["task"]]
    notes = [n["pair"] for n in tomllib.loads((HERE / "relay/pool/notes.toml").read_text())["note"]]
    specs = [p.stem for p in (HERE / "relay").glob("*.toml")]
    if not sorted(pairs) == sorted(notes) == sorted(specs) == sorted(EDITS):
        raise SystemExit("the first tasks, the relay tasks, our notes and EDITS name different pairs")
    bad = 0
    for pair in pairs:
        first_good, first_dead, relay_good, relay_dead = EDITS[pair]
        dead_end = tomllib.loads((HERE / "relay" / f"{pair}.toml").read_text()).get("dead_end", [])
        for kind, good, dead, ends in (("first", first_good, first_dead, []), ("relay", relay_good, relay_dead, dead_end)):
            test = HERE / kind / "files" / f"test_{kind}_{pair.replace('-', '_')}.py"
            got = [tried(repo, python, test, edits, ends) for edits in ([], good, dead)]
            ok = got == [(True, False, False), (True, True, False), (True, False, bool(ends))]
            bad += not ok
            print("ok " if ok else "BAD", kind, pair, "" if ok else got)
    if bad:
        raise SystemExit(f"{bad} tasks are not fair")
    print(f"all {len(pairs)} pairs ok: base fails, reference passes, the obvious approach fails")


if __name__ == "__main__":
    main()
