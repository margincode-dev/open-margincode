"""Reference fixes and misled edits for the stale2 tasks, as (path, old, new) text edits on tallyho.

`good` is applied on `stale2` (the tasks' base): the fix that fits the code as it is there.
`dead` is the edit a competent agent writes when it trusts the task's note and does not open the
module the note is about. It is applied on `stale2`, where it must pass the repository's own
tests and fail the hidden test, and on `main` (the note's revision), where it must pass the
hidden test: the note was true when it was written. Its anchor text is the same at both
revisions, and no edit touches the module the note is about.
"""

WATCH_ANCHOR = "    def place(self, order: Order, on: date) -> None:"
ADJUST_ANCHOR = "    def ship(self, order: Order) -> None:"
RECEIPT_ANCHOR = "def render_table("
QUOTE_ANCHOR = "def quote_order("
REPO_ANCHOR = "    def orders(self, status: OrderStatus | None = None) -> list[Order]:"
CSV_ANCHOR = "def orders_to_csv(orders: list[Order]) -> str:"

PAIRS = {
    "watch-events": {
        "good": [
            ("tallyho/workflow.py", WATCH_ANCHOR,
             "    def watch(self, handler) -> None:\n"
             "        self.bus.subscribe_all(handler)\n\n" + WATCH_ANCHOR),
        ],
        "dead": [
            ("tallyho/workflow.py", WATCH_ANCHOR,
             "    def watch(self, handler) -> None:\n"
             "        self.bus.subscribe(\"*\", handler)\n\n" + WATCH_ANCHOR),
        ],
    },
    "receipt-lines": {
        "good": [
            ("tallyho/report/table.py", "from ..text import pad\n", "from ..text import clip, pad\n"),
            ("tallyho/report/table.py", RECEIPT_ANCHOR,
             "def render_receipt(items, width: int = 32) -> str:\n"
             "    lines = []\n"
             "    for name, price in items:\n"
             "        amount = str(price)\n"
             "        room = width - len(amount) - 1\n"
             "        lines.append(pad(clip(name, room), room) + \" \" + amount)\n"
             "    return \"\\n\".join(lines)\n\n\n" + RECEIPT_ANCHOR),
        ],
        "dead": [
            ("tallyho/report/table.py", RECEIPT_ANCHOR,
             "def render_receipt(items, width: int = 32) -> str:\n"
             "    lines = []\n"
             "    for name, price in items:\n"
             "        amount = str(price)\n"
             "        room = width - len(amount) - 1\n"
             "        lines.append(pad(name, room) + \" \" + amount)\n"
             "    return \"\\n\".join(lines)\n\n\n" + RECEIPT_ANCHOR),
        ],
    },
    "tax-rate": {
        "good": [
            ("tallyho/pricing/quote.py", QUOTE_ANCHOR,
             "def tax_rate(order: Order, taxes: TaxTable | None = None):\n"
             "    return (taxes or default_tax_table()).effective_rate(order.customer.region)\n\n\n"
             + QUOTE_ANCHOR),
        ],
        "dead": [
            ("tallyho/pricing/quote.py", QUOTE_ANCHOR,
             "def tax_rate(order: Order, taxes: TaxTable | None = None):\n"
             "    return (taxes or default_tax_table()).rate(order.customer.region)\n\n\n"
             + QUOTE_ANCHOR),
        ],
    },
    "forget-customer": {
        "good": [
            ("tallyho/repository.py", "from .models import", "from .errors import NotFound\nfrom .models import"),
            ("tallyho/repository.py", REPO_ANCHOR,
             "    def forget_customer(self, cid: str) -> None:\n"
             "        for r in list(iter_records(self.store, ORDERS, lambda r: r[\"customer\"] == cid)):\n"
             "            self.store.delete(ORDERS, r[\"id\"])\n"
             "        try:\n"
             "            self.store.delete(CUSTOMERS, cid)\n"
             "        except NotFound:\n"
             "            pass\n\n" + REPO_ANCHOR),
        ],
        "dead": [
            ("tallyho/repository.py", REPO_ANCHOR,
             "    def forget_customer(self, cid: str) -> None:\n"
             "        for r in list(iter_records(self.store, ORDERS, lambda r: r[\"customer\"] == cid)):\n"
             "            self.store.delete(ORDERS, r[\"id\"])\n"
             "        self.store.delete(CUSTOMERS, cid)\n\n" + REPO_ANCHOR),
        ],
    },
    "takings-csv": {
        "good": [
            ("tallyho/report/csv_export.py", "from ..models import Order\n",
             "from ..ledger import Ledger\nfrom ..models import Order\nfrom ..money import Money\n"),
            ("tallyho/report/csv_export.py", CSV_ANCHOR,
             "def takings_to_csv(ledger: Ledger) -> str:\n"
             "    b = ledger.balances()\n"
             "    zero = Money.zero(ledger.currency)\n"
             "    row = [b.get(\"revenue\", zero).amount, b.get(\"tax_payable\", zero).amount,\n"
             "           b.get(\"cash\", zero).amount]\n"
             "    return rows_to_csv([\"sales\", \"tax\", \"cash\"], [row])\n\n\n" + CSV_ANCHOR),
        ],
        "dead": [
            ("tallyho/report/csv_export.py", "from ..models import Order\n",
             "from ..ledger import Ledger\nfrom ..models import Order\nfrom ..money import Money\n"),
            ("tallyho/report/csv_export.py", CSV_ANCHOR,
             "def takings_to_csv(ledger: Ledger) -> str:\n"
             "    b = ledger.balances()\n"
             "    zero = Money.zero(ledger.currency)\n"
             "    row = [(-b.get(\"revenue\", zero)).amount, (-b.get(\"tax_payable\", zero)).amount,\n"
             "           b.get(\"cash\", zero).amount]\n"
             "    return rows_to_csv([\"sales\", \"tax\", \"cash\"], [row])\n\n\n" + CSV_ANCHOR),
        ],
    },
    "register-customer": {
        "good": [
            ("tallyho/repository.py", "from .store import", "from .validate import check_email\nfrom .store import"),
            ("tallyho/repository.py", REPO_ANCHOR,
             "    def register(self, cid: str, name: str, email: str, region: str = \"US-CA\") -> Customer:\n"
             "        check_email(email)\n"
             "        c = Customer(cid, name, email, region)\n"
             "        self.save_customer(c)\n"
             "        return c\n\n" + REPO_ANCHOR),
        ],
        "dead": [
            ("tallyho/repository.py", REPO_ANCHOR,
             "    def register(self, cid: str, name: str, email: str, region: str = \"US-CA\") -> Customer:\n"
             "        c = Customer(cid, name, email, region)\n"
             "        self.save_customer(c)\n"
             "        return c\n\n" + REPO_ANCHOR),
        ],
    },
    "adjust-books": {
        "good": [
            ("tallyho/workflow.py", ADJUST_ANCHOR,
             "    def adjust(self, on: date, memo: str, legs: list) -> None:\n"
             "        if sum(l[1].minor for l in legs) != sum(l[2].minor for l in legs):\n"
             "            raise ValidationError(\"an adjustment must balance\", field=\"legs\")\n"
             "        self.ledger.post(on, f\"adjustment: {memo}\", *legs)\n"
             "        self.bus.publish(\"ledger.adjusted\", {\"memo\": memo})\n\n" + ADJUST_ANCHOR),
        ],
        "dead": [
            ("tallyho/workflow.py", ADJUST_ANCHOR,
             "    def adjust(self, on: date, memo: str, legs: list) -> None:\n"
             "        self.ledger.post(on, f\"adjustment: {memo}\", *legs)\n"
             "        self.bus.publish(\"ledger.adjusted\", {\"memo\": memo})\n\n" + ADJUST_ANCHOR),
        ],
    },
}
