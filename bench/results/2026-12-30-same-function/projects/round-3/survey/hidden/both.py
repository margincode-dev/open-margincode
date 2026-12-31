import unittest
from survey.tally import Question, summarise

Q = Question("d", "Drink?", ("tea", "coffee"))


class Hidden(unittest.TestCase):
    def test_lists_are_matched_loosely_and_counted_once(self):
        result = summarise(Q, [["Tea", "tea ", "COFFEE"], [" Coffee"]])
        self.assertEqual(result["counts"], {"tea": 1, "coffee": 2})
        self.assertEqual(result["total"], 2)
        self.assertEqual(result["shares"], {"tea": 50, "coffee": 100})


if __name__ == '__main__':
    unittest.main()
