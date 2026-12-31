import unittest
from docshare.access import Document, User, can


class Hidden(unittest.TestCase):
    def test_group_grant(self):
        doc = Document("d", "ann", group_actions={"ops": {"write"}})
        self.assertTrue(can(User("bo", groups=("x", "ops")), "write", doc))
        self.assertFalse(can(User("bo", groups=("ops",)), "delete", doc))
        self.assertFalse(can(User("bo", groups=("x",)), "write", doc))


if __name__ == '__main__':
    unittest.main()
