import unittest
from tidy.names import clean_name, plan_renames


class Tests(unittest.TestCase):
    def test_hyphenates(self):
        self.assertEqual(clean_name("My Report (final).PDF"), "my-report-final.pdf")

    def test_no_clashes(self):
        self.assertEqual(plan_renames(["A b.txt", "a-b.txt"]),
                         {"A b.txt": "a-b.txt", "a-b.txt": "a-b-2.txt"})


if __name__ == "__main__":
    unittest.main()
