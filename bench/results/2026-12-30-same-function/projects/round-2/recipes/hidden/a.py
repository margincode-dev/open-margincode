import unittest
from recipes.scaling import Ingredient, Recipe, scale_recipe


def scaled(servings, *items):
    result = scale_recipe(Recipe("Cake", 4, list(items)), servings)
    return [(i.quantity, i.unit) for i in result.ingredients]


class Hidden(unittest.TestCase):
    def test_kg_and_l(self):
        self.assertEqual(scaled(8, Ingredient("flour", 600, "g"), Ingredient("milk", 500, "ml")), [(1.2, "kg"), (1, "l")])

    def test_tsp(self):
        self.assertEqual(scaled(12, Ingredient("salt", 1, "tsp"), Ingredient("oil", 1.5, "tbsp")), [(1, "tbsp"), (4.5, "tbsp")])

    def test_small_stays(self):
        self.assertEqual(scaled(8, Ingredient("sugar", 100, "g")), [(200, "g")])

if __name__ == '__main__':
    unittest.main()
