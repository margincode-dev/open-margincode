import unittest
from quiz.scoring import Question, score_round

QS = [Question(str(i), "yes", 2) for i in range(5)]
Y, N = "yes", "no"


class Hidden(unittest.TestCase):
    def test_streak_and_penalty(self):
        self.assertEqual(score_round(QS, [Y, Y, Y, N, Y], penalty=3)["score"], 6)

    def test_floor_after_everything(self):
        self.assertEqual(score_round(QS, [N, Y, Y, Y, N], penalty=4)["score"], 0)
        self.assertEqual(score_round(QS, [N, Y, Y, Y, None], penalty=4)["score"], 3)


if __name__ == '__main__':
    unittest.main()
