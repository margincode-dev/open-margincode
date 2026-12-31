import unittest
from washing.sorter import Item, parse_item, sort_loads

def item(name, grams, delicate=False):
    return Item(name, "white", 40, grams, delicate)


def names(loads):
    return sorted([i.name for i in load.items] for load in loads)


class Tests(unittest.TestCase):
    def test_earlier_delicate_load_filled_to_half_drum(self):
        loads = sort_loads([item("a", 1500, True), item("b", 2000, True), item("c", 1000, True),
                            item("tee", 2000)], 5000)
        self.assertEqual(names(loads), [["a", "c"], ["b"], ["tee"]])


if __name__ == "__main__":
    unittest.main()
