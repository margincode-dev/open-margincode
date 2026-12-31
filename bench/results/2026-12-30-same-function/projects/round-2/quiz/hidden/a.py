import unittest
from quiz.scoring import Question, score_round

QS = [Question(str(i), "yes", 2) for i in range(5)]
Y, N = "yes", "no"


class Hidden(unittest.TestCase):
    def test_streak(self):
        self.assertEqual(score_round(QS, [Y] * 5), {"score": 13, "correct": 5})

    def test_pass_and_wrong_break_run(self):
        self.assertEqual(score_round(QS, [Y, Y, None, Y, Y])["score"], 8)
        self.assertEqual(score_round(QS, [Y, Y, N, Y, Y])["score"], 8)


if __name__ == '__main__':
    unittest.main()
