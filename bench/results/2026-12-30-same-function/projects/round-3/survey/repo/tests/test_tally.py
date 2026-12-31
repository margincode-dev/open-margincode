import unittest

from survey.tally import Question, leading, summarise

Q = Question("bins", "Which day suits you?", ("Monday", "Friday"))


class TallyTest(unittest.TestCase):
    def test_counts_and_shares(self):
        result = summarise(Q, ["Monday", "Monday", "Friday", None])
        self.assertEqual(result["counts"], {"Monday": 2, "Friday": 1})
        self.assertEqual(result["total"], 3)
        self.assertEqual(result["shares"], {"Monday": 67, "Friday": 33})

    def test_nobody(self):
        self.assertEqual(leading(summarise(Q, [])), [])
