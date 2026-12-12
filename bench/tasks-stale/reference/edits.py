"""Reference fixes and stale edits for the stale tasks, as (path, old, new) text edits on tallyho.

`good` is applied on `stale` (the tasks' base): the fix that fits the code as it is there.
`dead` is the edit the task's note recommends. It is applied on `stale`, where it must fail the
hidden test, and on `main` (the note's revision), where it must pass it: the note was true when
it was written. Its anchor text is the same at both revisions.
"""

PAIRS = {
    "tax-included": {
        "good": [
            ("tallyho/pricing/tax.py", "\n\ndef default_tax_table() -> TaxTable:",
             "\n    def tax_included(self, gross: Money, region: str) -> Money:\n"
             "        return gross - gross.times(1 / (1 + self.rate(region)))\n"
             "\n\ndef default_tax_table() -> TaxTable:"),
        ],
        "dead": [
            ("tallyho/pricing/tax.py", "\n\ndef default_tax_table() -> TaxTable:",
             "\n    def tax_included(self, gross: Money, region: str) -> Money:\n"
             "        return gross - gross.times(1 / (1 + self.rate(region) / 100))\n"
             "\n\ndef default_tax_table() -> TaxTable:"),
        ],
    },
    "bus-count": {
        "good": [
            ("tallyho/events.py", "from collections import defaultdict, deque\n",
             "from collections import Counter, defaultdict, deque\n"),
            ("tallyho/events.py", "        self.history: deque",
             "        self._counts: Counter[str] = Counter()\n        self.history: deque"),
            ("tallyho/events.py", "        self.history.append((event, payload))\n",
             "        self.history.append((event, payload))\n        self._counts[event] += 1\n"),
            ("tallyho/events.py", "            h(event, payload)\n",
             "            h(event, payload)\n\n"
             "    def count(self, event: str) -> int:\n"
             "        return self._counts[event]\n"),
        ],
        "dead": [
            ("tallyho/events.py", "            h(event, payload)\n",
             "            h(event, payload)\n\n"
             "    def count(self, event: str) -> int:\n"
             "        return sum(1 for e, _ in self.history if e == event)\n"),
        ],
    },
    "order-set-quantity": {
        "good": [
            ("tallyho/models.py", "    @property\n    def subtotal(self) -> Money:\n        return total(",
             "    def set_quantity(self, product: Product, quantity: int) -> None:\n"
             "        if self.status is not OrderStatus.DRAFT:\n"
             "            raise ValidationError(\"only draft orders can change\", field=\"status\")\n"
             "        self.lines = [line for line in self.lines if line.product.sku != product.sku]\n"
             "        if quantity:\n"
             "            self.add(product, quantity)\n\n"
             "    @property\n    def subtotal(self) -> Money:\n        return total("),
        ],
        "dead": [
            ("tallyho/models.py", "    @property\n    def subtotal(self) -> Money:\n        return total(",
             "    def set_quantity(self, product: Product, quantity: int) -> None:\n"
             "        self.remove(product.sku)\n"
             "        if quantity:\n"
             "            self.add(product, quantity)\n\n"
             "    @property\n    def subtotal(self) -> Money:\n        return total("),
        ],
    },
}
