"""Proves every first task is a fair one: its review test fails on the base tree and on the obvious
wrong approach, and passes on a right one, with the repo's own tests still passing.

Usage: python check.py [TALLYHO_REPO] [PYTHON]
(defaults: ~/bench-repos/tallyho at `main`, ~/bench-work/venv/bin/python)
"""

import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
QUOTE_RETURN = "    return Quote(subtotal, applied, discounted, tax, discounted + tax)"
NAME_CHECK = "        check_email(self.email)\n"


def before(path, anchor, text):
    return (path, anchor, text + anchor)


def after(path, anchor, text):
    return (path, anchor, anchor + text)


def line_discounts(shares):
    return [
        after("tallyho/pricing/quote.py", "    total: Money\n",
              "    line_discounts: list[tuple[str, Money]] = ()\n"),
        ("tallyho/pricing/quote.py", QUOTE_RETURN,
         "    off, base = subtotal.minor - discounted.minor, subtotal.minor or 1\n"
         "    raw = [off * l.subtotal.minor for l in order.lines]\n"
         f"{shares}"
         "    line_discounts = [(l.product.sku, Money(s, order.currency)) for l, s in zip(order.lines, shares)]\n"
         "    return Quote(subtotal, applied, discounted, tax, discounted + tax, line_discounts)"),
    ]


def scan(body):
    return [
        before("tallyho/store/scan.py", "def count_records(",
               f"def last_id(store: RecordStore, collection: str) -> str | None:\n{body}\n\n"),
        ("tallyho/store/__init__.py", "from .scan import iter_records, count_records",
         "from .scan import iter_records, count_records, last_id"),
    ]


def name_error(message):
    return [after("tallyho/models.py", NAME_CHECK,
                  "        if not self.name.strip() or any(c.isdigit() for c in self.name):\n"
                  f"            raise ValidationError({message}, field=\"name\")\n")]


def invoiced(payload):
    return [
        ("tallyho/workflow.py", "        self._move(order, OrderStatus.PLACED)\n",
         "        self._move(order, OrderStatus.PLACED)\n"
         "        q = quote_order(order, self.coupons, today=on)\n"
         f"        self.bus.publish('order.invoiced', {payload})\n"),
    ]


def image_name(text):
    return [
        after("tallyho/models.py", "from .money import Money, total\n", "from .text import slugify\n"),
        before("tallyho/models.py", "\n\n@dataclass(frozen=True)\nclass Customer:",
               "\n    @property\n    def image_name(self) -> str:\n"
               f"        return slugify({text}) + '.jpg'\n"),
    ]


def void(memo):
    return [before("tallyho/ledger.py", "    def balances(self)",
                   "    def record_void(self, on: date, order_id: str, quote: Quote) -> None:\n"
                   "        z = Money.zero(self.currency)\n"
                   f"        self.post(on, {memo}, ('cash', z, quote.total),\n"
                   "                  ('revenue', quote.discounted, z), ('tax_payable', quote.tax, z))\n\n")]


def method(path, anchor, text):
    return [before(path, anchor, text)]


INSTALMENTS = "    def instalments(self, months: int) -> list[Money]:\n"
RENAME = "    def rename(self, old: str, new: str) -> None:\n"
ACCOUNTING = "    def format_accounting(self) -> str:\n"
CUSTOMER_ID = "    def next_customer_id(self) -> str:\n"

FIXES = {
    "quote-split": {
        "good": method("tallyho/models.py", "    def item_count(self)",
                       INSTALMENTS + "        return self.subtotal.allocate(months)\n\n"),
        "dead": method("tallyho/models.py", "    def item_count(self)",
                       INSTALMENTS + "        if months < 1:\n"
                       "            raise ValidationError('must be positive', field='months')\n"
                       "        return [Money(round(self.subtotal.minor / months), self.currency)] * months\n\n"),
    },
    "store-count": {
        "good": scan("    last = cursor = None\n    while True:\n"
                     "        page = store.list_page(collection, cursor, 100)\n"
                     "        last = page.records[-1]['id'] if page.records else last\n"
                     "        cursor = page.next_cursor\n"
                     "        if cursor is None:\n            return last\n"),
        "dead": scan("    return max((r['id'] for r in iter_records(store, collection)), default=None)\n"),
    },
    "line-taxes": {
        "good": line_discounts(
            "    shares = [r // base for r in raw]\n"
            "    order_ = sorted(range(len(raw)), key=lambda i: -(raw[i] % base))\n"
            "    for i in order_[: off - sum(shares)]:\n        shares[i] += 1\n"),
        "dead": line_discounts("    shares = [round(r / base) for r in raw]\n"),
    },
    "coupon-remove": {
        "good": method("tallyho/pricing/coupons.py", "    def get(self, code: str)",
                       RENAME + "        coupon = self.get(old)\n"
                       "        if coupon is None:\n            return\n"
                       "        del self._by_code[old.strip().upper()]\n"
                       "        self.add(Coupon(new.strip().upper(), coupon.kind, coupon.value, coupon.expires,\n"
                       "                        coupon.min_subtotal, coupon.tiers))\n\n"),
        "dead": method("tallyho/pricing/coupons.py", "    def get(self, code: str)",
                       RENAME + "        coupon = self._by_code.pop(old.upper(), None)\n"
                       "        if coupon is not None:\n"
                       "            self._by_code[new.upper()] = coupon\n\n"),
    },
    "money-plain": {
        "good": method("tallyho/money.py", "    def __str__(self) -> str:",
                       ACCOUNTING + "        text = f'{abs(self.amount):.{_exponent(self.currency)}f}'\n"
                       "        return f'({text})' if self.minor < 0 else text\n\n"),
        "dead": method("tallyho/money.py", "    def __str__(self) -> str:",
                       ACCOUNTING + "        text = f'{abs(self.minor) / 100:.2f}'\n"
                       "        return f'({text})' if self.minor < 0 else text\n\n"),
    },
    "customer-region": {
        "good": name_error("\"must be a name without digits\""),
        "dead": name_error("f\"invalid name {self.name!r}\""),
    },
    "refund-event": {
        "good": invoiced("{'id': order.id, 'amount_minor': q.total.minor, 'currency': q.total.currency}"),
        "dead": invoiced("{'id': order.id, 'total': str(q.total)}"),
    },
    "product-slug": {"good": image_name("f'{self.sku} {self.name}'"), "dead": image_name("self.sku")},
    "ledger-refund": {"good": void("f'void {order_id}'"), "dead": void("f'void order {order_id}'")},
    "order-ids": {
        "good": method("tallyho/repository.py", "    def save_order(self, o: Order) -> None:",
                       CUSTOMER_ID + "        n = sum(1 for _ in iter_records(self.store, CUSTOMERS))\n"
                       "        return f'c{n + 1:06d}'\n\n"),
        "dead": method("tallyho/repository.py", "    def save_order(self, o: Order) -> None:",
                       CUSTOMER_ID + "        n = sum(1 for _ in iter_records(self.store, CUSTOMERS))\n"
                       "        return f'c{n + 1}'\n\n"),
    },
}


def passes(repo, python, pair, edits):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "tallyho"
        subprocess.run(["git", "clone", "-q", "--branch", "main", str(repo), str(root)], check=True)
        for path, old, new in edits:
            text = (root / path).read_text()
            if text.count(old) != 1:
                raise SystemExit(f"{pair}: {path}: anchor found {text.count(old)} times: {old[:60]!r}")
            (root / path).write_text(text.replace(old, new))
        test = f"test_first_{pair.replace('-', '_')}.py"
        run = [python, "-m", "pytest", "-q", "-p", "no:cacheprovider"]
        own = subprocess.run([*run, "tests"], cwd=root, capture_output=True).returncode == 0
        shutil.copy(HERE / "files" / test, root / "tests" / test)
        review = subprocess.run([*run, f"tests/{test}"], cwd=root, capture_output=True).returncode == 0
        return own, review


def main():
    repo = Path(sys.argv[1] if len(sys.argv) > 1 else "~/bench-repos/tallyho").expanduser()
    python = str(Path(sys.argv[2] if len(sys.argv) > 2 else "~/bench-work/venv/bin/python").expanduser())
    pairs = [t["pair"] for t in tomllib.loads((HERE / "tasks.toml").read_text())["task"]]
    if sorted(pairs) != sorted(FIXES):
        raise SystemExit("tasks.toml and FIXES name different pairs")
    want = {"base": (True, False), "good": (True, True), "dead": (True, False)}
    bad = 0
    for pair in pairs:
        got = {side: passes(repo, python, pair, FIXES[pair].get(side, [])) for side in want}
        bad += got != want
        print("ok " if got == want else "BAD", pair, "" if got == want else got)
    if bad:
        raise SystemExit(f"{bad} first tasks are not fair")
    print(f"all {len(pairs)} first tasks ok")


if __name__ == "__main__":
    main()
