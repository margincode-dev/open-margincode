import unittest
from tidy.names import clean_name, plan_renames


class Tests(unittest.TestCase):
    def test_accents_become_plain_letters(self):
        self.assertEqual(clean_name("Résumé Zoë.doc"), "resume-zoe.doc")

    def test_already_decomposed(self):
        self.assertEqual(clean_name("Cafe\u0301.txt"), "cafe.txt")


if __name__ == "__main__":
    unittest.main()
