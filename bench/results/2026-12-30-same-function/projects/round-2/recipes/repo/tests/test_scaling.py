import unittest
from recipes.scaling import Ingredient, Recipe, parse_ingredient, scale_recipe


def scaled(servings, *items):
    result = scale_recipe(Recipe("Cake", 4, list(items)), servings)
    return [(i.quantity, i.unit) for i in result.ingredients]


class ScaleTest(unittest.TestCase):
    def test_doubles(self):
        self.assertEqual(scaled(8, Ingredient("flour", 200, "g")), [(400, "g")])

    def test_parse(self):
        self.assertEqual(parse_ingredient('2 tsp salt'), Ingredient('salt', 2.0, 'tsp'))


if __name__ == '__main__':
    unittest.main()
