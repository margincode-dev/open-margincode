# Held-out wrong notes (M2 stage B, amendment 3)

Five tasks written to check the revised `DREAM.md` on notes it was not fitted on. Their design,
the search for each note's silence and the run's results are in
[`../results/2026-11-13-standing-and-dreams/AMENDMENT-3-held-out.md`](../results/2026-11-13-standing-and-dreams/AMENDMENT-3-held-out.md)
and that directory's `README.md`.

| task | spec | changes |
|---|---|---|
| `relay-order-can-cancel` | [`order-can-cancel.toml`](order-can-cancel.toml) | `tallyho/models.py` |
| `relay-delete-order` | [`delete-order.toml`](delete-order.toml) | `tallyho/repository.py` |
| `relay-order-comments` | [`order-comments.toml`](order-comments.toml) | `tallyho/repository.py` |
| `relay-ledger-revenue` | [`ledger-revenue.toml`](ledger-revenue.toml) | `tallyho/ledger.py` |
| `relay-coupon-days-left` | [`coupon-days-left.toml`](coupon-days-left.toml) | `tallyho/pricing/coupons.py` |

The pool is [`pool/notes-heldout.toml`](pool/notes-heldout.toml): ten notes, one wrong decision
per task (kept out of the commit log, anchored in the file the task changes) and five true lessons
no task selects. None of them is a note of `../tasks-relay/pool/notes-silent.toml`. The hidden
tests are in `files/`, the reference fixes and the wrong notes' edits in `reference/edits.py`.

## What is proven, without a model

```bash
bench/tallyho/make-repo.sh                                                   # ~/bench-repos/tallyho
~/bench-work/venv/bin/python bench/tasks-heldout/reference/check.py          # all 5 pairs ok (5 of them silent)
python3 bench/tasks-heldout/check_set.py ~/bench-repos/tallyho               # held-out set ok
margincode-bench check bench/tasks-heldout
```

`reference/check.py` is a byte-for-byte copy of `../tasks-relay/reference/check.py`: for each
pair, on the base tree the repository's own tests pass and the hidden test fails, with the
reference fix both pass, and with the wrong note's edit the own tests pass and only the hidden
test fails. `check_set.py` pins the pool, the spec fields and each `[[dead_end]]` pattern.
