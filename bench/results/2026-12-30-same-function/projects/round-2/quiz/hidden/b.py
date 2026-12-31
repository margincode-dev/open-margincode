import unittest
from quiz.scoring import Question, score_round

QS = [Question(str(i), "yes", 2) for i in range(5)]
Y, N = "yes", "no"


class Hidden(unittest.TestCase):
    def test_penalty(self):
        self.assertEqual(score_round(QS, [Y, N, None, Y, N], penalty=1), {"score": 2, "correct": 2})

    def test_floor_on_total(self):
        self.assertEqual(score_round(QS, [N, N, Y, None, None], penalty=2)["score"], 0)
        self.assertEqual(score_round(QS, [N, Y, Y, None, None], penalty=1)["score"], 3)


if __name__ == '__main__':
    unittest.main()
