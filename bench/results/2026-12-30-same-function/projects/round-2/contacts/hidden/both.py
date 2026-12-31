import unittest
from importer.cleaning import clean_rows


def row(name, email):
    return {"name": name, "email": email, "city": ""}


def names(rows):
    return [r["name"] for r in clean_rows(rows)]


class Hidden(unittest.TestCase):
    def test_nameless_row_does_not_claim_address(self):
        rows = [row("", "a@x.org"), row("Ann", "A@x.org"), row("Cy", "a@x.org")]
        self.assertEqual(names(rows), ["Ann"])


if __name__ == '__main__':
    unittest.main()
