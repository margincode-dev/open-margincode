# helpsearch

Ranks help-centre articles for a search query.

## House rules

- An article that contains none of the query's words is never returned.
- All points are added up first; percentage boosts are applied to the whole total.
- Scores are whole numbers; percentages are rounded down.
- Results are deterministic: equal scores are settled by title.

Tests: `python3 -m unittest discover -s tests -t .`
