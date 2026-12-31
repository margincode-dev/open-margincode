import unittest
from washing.sorter import Item, parse_item, sort_loads


class Tests(unittest.TestCase):
    def test_colours_apart(self):
        loads = sort_loads([Item("tee", "white", 40, 200), Item("jeans", "dark", 30, 700)], 5000)
        self.assertEqual([load.colour for load in loads], ["dark", "white"])

    def test_parse(self):
        self.assertEqual(parse_item("scarf, Red, 30, 100, delicate"), Item("scarf", "red", 30, 100, True))


if __name__ == "__main__":
    unittest.main()
