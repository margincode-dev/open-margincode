import unittest
from washing.sorter import Item, parse_item, sort_loads

def item(name, grams, delicate=False):
    return Item(name, "white", 40, grams, delicate)


def names(loads):
    return sorted([i.name for i in load.items] for load in loads)


class Tests(unittest.TestCase):
    def test_delicates_apart(self):
        loads = sort_loads([item("tee", 200), item("silk", 100, True)], 5000)
        self.assertEqual(names(loads), [["silk"], ["tee"]])

    def test_delicates_half_drum(self):
        loads = sort_loads([item("a", 1500, True), item("b", 1000, True), item("c", 1000, True)], 5000)
        self.assertEqual(names(loads), [["a", "b"], ["c"]])


if __name__ == "__main__":
    unittest.main()
