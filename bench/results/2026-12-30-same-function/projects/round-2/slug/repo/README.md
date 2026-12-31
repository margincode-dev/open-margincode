# blog

URL slugs for blog posts.

## House rules

- A slug is lowercase ASCII letters and digits joined by single hyphens; it never starts or ends
  with one.
- A length limit covers the whole slug, any suffix included. To make room, the words are cut, never
  the suffix.
- A reserved word is never handed out as a slug.

Tests: `python3 -m unittest discover -s tests -t .`
