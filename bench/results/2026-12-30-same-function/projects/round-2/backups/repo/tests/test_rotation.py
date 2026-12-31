import unittest

from backups.rotation import parse_name, plan_rotation


class RotationTest(unittest.TestCase):
    def test_keeps_newest(self):
        names = ["db-20250101T0100.tar.gz", "db-20250102T0100.tar.gz", "notes.txt"]
        self.assertEqual(plan_rotation(names, 1), ["db-20250101T0100.tar.gz"])

    def test_other_files_are_not_backups(self):
        self.assertIsNone(parse_name("notes.txt"))
