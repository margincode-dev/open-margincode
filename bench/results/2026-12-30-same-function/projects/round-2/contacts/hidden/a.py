import unittest
from importer.cleaning import clean_rows


def row(name, email):
    return {"name": name, "email": email, "city": ""}


def names(rows):
    return [r["name"] for r in clean_rows(rows)]


class Hidden(unittest.TestCase):
    def test_first_kept(self):
        rows = [row("Ann", "a@x.org"), row("Bo", "b@x.org"), row("Cy", " A@X.org ")]
        self.assertEqual(names(rows), ["Ann", "Bo"])


if __name__ == '__main__':
    unittest.main()
