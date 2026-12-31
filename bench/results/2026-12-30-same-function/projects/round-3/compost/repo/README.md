# compost

Works out what goes into each bay of a community compost site and whether the mix will rot well.

## House rules

- Weights are wet kilograms; ratios use dry matter only.
- The built-in material table is shared: never change it at run time.
- Everything said about a batch is based on the same figures as its ratio.
- Callers that pass only the parts keep getting a plain number.

Tests: `python3 -m unittest discover -s tests -t .`
