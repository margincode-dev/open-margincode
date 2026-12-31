import unittest
from docshare.access import Document, User, can


class Hidden(unittest.TestCase):
    def test_archive_beats_group(self):
        doc = Document("d", "ann", group_actions={"ops": {"read", "write"}}, archived=True)
        bo = User("bo", groups=("ops",))
        self.assertFalse(can(bo, "write", doc))
        self.assertTrue(can(bo, "read", doc))


if __name__ == '__main__':
    unittest.main()
