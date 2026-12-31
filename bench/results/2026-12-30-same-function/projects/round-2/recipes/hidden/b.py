import unittest
from recipes.scaling import Ingredient, Recipe, scale_recipe


def scaled(servings, *items):
    result = scale_recipe(Recipe("Cake", 4, list(items)), servings)
    return [(i.quantity, i.unit) for i in result.ingredients]


class Hidden(unittest.TestCase):
    def test_fixed_kept(self):
        self.assertEqual(scaled(12, Ingredient("oil", 1, "tbsp", True), Ingredient("eggs", 2, "whole")), [(1, "tbsp"), (6, "whole")])

if __name__ == '__main__':
    unittest.main()
