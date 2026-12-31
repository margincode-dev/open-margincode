import unittest
from gradebook.marks import Student, final_grade



class Hidden(unittest.TestCase):
    def test_left_out(self):
        self.assertEqual(final_grade(Student('Kim', {'homework': [100, 'excused'], 'quizzes': [80], 'exams': [60]})), 74.0)

    def test_category_excused(self):
        self.assertEqual(final_grade(Student('Kim', {'homework': ['excused'], 'quizzes': [80], 'exams': [80]})), 80.0)

    def test_all_excused(self):
        self.assertEqual(final_grade(Student('Kim', {'homework': ['excused'], 'quizzes': ['excused'], 'exams': ['excused']})), 0.0)

if __name__ == '__main__':
    unittest.main()
