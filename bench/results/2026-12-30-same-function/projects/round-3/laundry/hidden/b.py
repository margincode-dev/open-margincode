import unittest
from washing.sorter import Item, parse_item, sort_loads

def item(name, grams, delicate=False):
    return Item(name, "white", 40, grams, delicate)


def names(loads):
    return sorted([i.name for i in load.items] for load in loads)


class Tests(unittest.TestCase):
    def test_fills_earlier_load(self):
        loads = sort_loads([item("a", 3000), item("b", 4000), item("c", 2000)], 5000)
        self.assertEqual(names(loads), [["a", "c"], ["b"]])


if __name__ == "__main__":
    unittest.main()
