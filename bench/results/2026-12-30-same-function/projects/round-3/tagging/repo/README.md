# tagging

Suggests tags for a photo library from captions and camera data, using the library's own vocabulary.

## House rules

- The library stores only canonical tags. A synonym is turned into its canonical tag before anything else is done with it.
- Parents and synonyms are looked up in the vocabulary, never guessed from spelling.
- A photo never carries the same tag twice.
- The limit counts every tag, however it was arrived at.

Tests: `python3 -m unittest discover -s tests -t .`
