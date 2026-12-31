import unittest

from importer.cleaning import clean_rows, import_text


class CleanTest(unittest.TestCase):
    def test_tidies_and_filters(self):
        rows = [{"name": " Ann   Lee ", "email": "A@X.org"}, {"name": "Bo", "email": "none"}]
        self.assertEqual(clean_rows(rows), [{"name": "Ann Lee", "email": "a@x.org", "city": ""}])

    def test_round_trip(self):
        text = "Name,Email,City\nAnn,a@x.org,Ede\n"
        self.assertEqual(import_text(text), "name,email,city\nAnn,a@x.org,Ede\n")
