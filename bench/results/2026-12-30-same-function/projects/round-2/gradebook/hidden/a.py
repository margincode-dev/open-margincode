import unittest
from gradebook.marks import Student, final_grade



class Hidden(unittest.TestCase):
    def test_drops_lowest(self):
        self.assertEqual(final_grade(Student('Kim', {'homework': [100], 'quizzes': [40, 80, 100], 'exams': [60]})), 77.0)

    def test_drops_missed(self):
        self.assertEqual(final_grade(Student('Kim', {'quizzes': [None, 100]})), 30.0)

    def test_single_kept(self):
        self.assertEqual(final_grade(Student('Kim', {'quizzes': [50]})), 15.0)

if __name__ == '__main__':
    unittest.main()
