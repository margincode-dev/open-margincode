import unittest

from quiz.scoring import Question, score_round

QUESTIONS = [Question("Capital of France?", "Paris"), Question("2 + 2?", "4", 2)]


class ScoreTest(unittest.TestCase):
    def test_correct_answers_score(self):
        self.assertEqual(score_round(QUESTIONS, ["  paris", "4"]), {"score": 3, "correct": 2})

    def test_pass_scores_nothing(self):
        self.assertEqual(score_round(QUESTIONS, [None, ""]), {"score": 0, "correct": 0})
