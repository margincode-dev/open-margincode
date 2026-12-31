import unittest
from survey.tally import Question, summarise

Q = Question("d", "Drink?", ("tea", "coffee"))


class Hidden(unittest.TestCase):
    def test_case_and_space(self):
        result = summarise(Q, [" Tea", "TEA ", "Coffee", "mud", "  ", None])
        self.assertEqual(result["counts"], {"tea": 2, "coffee": 1})
        self.assertEqual(result["total"], 3)
        self.assertEqual(result["shares"], {"tea": 67, "coffee": 33})


if __name__ == '__main__':
    unittest.main()
