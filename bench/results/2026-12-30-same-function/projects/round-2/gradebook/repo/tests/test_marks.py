import unittest
from gradebook.marks import Student, final_grade, letter



class GradeTest(unittest.TestCase):
    def test_weighted(self):
        self.assertEqual(final_grade(Student('Kim', {'homework': [100], 'quizzes': [80], 'exams': [60]})), 74.0)

    def test_letter(self):
        self.assertEqual(letter(80), 'B')


if __name__ == '__main__':
    unittest.main()
