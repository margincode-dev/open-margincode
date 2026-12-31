import unittest
from docshare.access import Document, User, can


class Hidden(unittest.TestCase):
    def test_nobody_changes_archived(self):
        doc = Document("d", "ann", public_actions=frozenset({"write"}), archived=True)
        for user in (User("ann"), User("root", is_admin=True), User("bo")):
            self.assertFalse(can(user, "write", doc))
            self.assertFalse(can(user, "delete", doc))

    def test_reading_unchanged(self):
        doc = Document("d", "ann", archived=True)
        self.assertTrue(can(User("ann"), "read", doc))
        self.assertTrue(can(User("root", is_admin=True), "comment", doc))
        self.assertFalse(can(User("bo"), "read", doc))


if __name__ == '__main__':
    unittest.main()
