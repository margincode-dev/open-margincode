import unittest
from gradebook.marks import Student, final_grade



class Hidden(unittest.TestCase):
    def test_excused_does_not_make_two(self):
        self.assertEqual(final_grade(Student('Kim', {'quizzes': [50, 'excused']})), 15.0)

    def test_drop_among_the_rest(self):
        self.assertEqual(final_grade(Student('Kim', {'homework': [100], 'quizzes': ['excused', 40, 90], 'exams': [60]})), 77.0)

if __name__ == '__main__':
    unittest.main()
