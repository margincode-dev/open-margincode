import unittest
from survey.tally import Question, summarise

Q = Question("d", "Drink?", ("tea", "coffee"))


class Hidden(unittest.TestCase):
    def test_multi(self):
        result = summarise(Q, [["tea", "coffee"], ["tea", "tea", "mud"], "coffee", [], None])
        self.assertEqual(result["counts"], {"tea": 2, "coffee": 2})
        self.assertEqual(result["total"], 3)
        self.assertEqual(result["shares"], {"tea": 67, "coffee": 67})


if __name__ == '__main__':
    unittest.main()
