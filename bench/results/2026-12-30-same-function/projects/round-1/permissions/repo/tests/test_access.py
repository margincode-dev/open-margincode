import unittest

from docshare.access import Document, User, allowed_actions, can, readable


class AccessTest(unittest.TestCase):
    def test_owner_and_stranger(self):
        doc = Document("plan", "ann", public_actions=frozenset({"read"}))
        self.assertTrue(can(User("ann"), "delete", doc))
        self.assertEqual(allowed_actions(User("bo"), doc), ["read"])

    def test_admin_and_listing(self):
        doc = Document("plan", "ann")
        self.assertTrue(can(User("root", is_admin=True), "write", doc))
        self.assertEqual(readable(User("bo"), [doc]), [])
