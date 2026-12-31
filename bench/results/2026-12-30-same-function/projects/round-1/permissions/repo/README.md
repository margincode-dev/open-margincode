# docshare

Decides who may read, comment on, write or delete a shared document.

## House rules

- Permissions from different sources add up.
- A restriction that comes from the state of a document always beats a permission, whatever its
  source, administrators and owners included.

Tests: `python3 -m unittest discover -s tests -t .`
