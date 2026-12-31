import unittest
from importer.cleaning import clean_rows


def row(name, email):
    return {"name": name, "email": email, "city": ""}


def names(rows):
    return [r["name"] for r in clean_rows(rows)]


class Hidden(unittest.TestCase):
    def test_blank_name_dropped(self):
        rows = [row("  ", "a@x.org"), row("Bo", "b@x.org"), {"email": "c@x.org"}]
        self.assertEqual(names(rows), ["Bo"])


if __name__ == '__main__':
    unittest.main()
