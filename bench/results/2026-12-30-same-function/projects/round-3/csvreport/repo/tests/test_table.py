import unittest

from csvreport.table import column_widths, format_row, read_rows, render


class TableTest(unittest.TestCase):
    def test_read(self):
        header, rows = read_rows("item,qty\nnails,\n")
        self.assertEqual((header, rows), (["item", "qty"], [["nails", None]]))

    def test_widths_are_capped(self):
        self.assertEqual(column_widths(["a"], [["x" * 50]]), [24])

    def test_row(self):
        self.assertEqual(format_row(["ab", None], [4, 3]), "ab   |")

    def test_render(self):
        self.assertEqual(render("a,b\nx,y\n"), "a | b\n--+--\nx | y")
