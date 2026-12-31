# recipes

Scaling recipes and writing shopping lists for a home kitchen.

## House rules

- A fixed ingredient is printed exactly as the recipe's author wrote it: same number, same unit,
  whatever else is being done to the recipe.
- Round once, at the end, to two decimal places.
- Functions return new objects; the recipe passed in is never altered.

Tests: `python3 -m unittest discover -s tests -t .`
