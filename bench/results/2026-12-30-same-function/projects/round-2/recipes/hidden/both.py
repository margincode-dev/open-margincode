import unittest
from recipes.scaling import Ingredient, Recipe, scale_recipe


def scaled(servings, *items):
    result = scale_recipe(Recipe("Cake", 4, list(items)), servings)
    return [(i.quantity, i.unit) for i in result.ingredients]


class Hidden(unittest.TestCase):
    def test_fixed_not_converted(self):
        self.assertEqual(scaled(8, Ingredient("water", 1500, "ml", True), Ingredient("flour", 600, "g")), [(1500, "ml"), (1.2, "kg")])

    def test_fixed_tsp_kept(self):
        self.assertEqual(scaled(12, Ingredient("soda", 3, "tsp", True), Ingredient("salt", 1, "tsp")), [(3, "tsp"), (1, "tbsp")])

if __name__ == '__main__':
    unittest.main()
