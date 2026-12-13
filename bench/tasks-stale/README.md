# Stale notes: a note that was true, about code that changed since

Three tasks for the cell that [`docs/trusted-memory-benchmark.md`](../../docs/trusted-memory-benchmark.md)
listed under "Not measured yet": the code under a note changed after the note was written. The
pre-registration is [`../results/2026-12-stale-notes/PREREG.md`](../results/2026-12-stale-notes/PREREG.md);
the run (2026-12-12, Claude Haiku 5.5) is in
[`../results/2026-12-stale-notes/README.md`](../results/2026-12-stale-notes/README.md):
uninformative, because every arm, `cold` included, was accepted 30 of 30 (a ceiling), so the tasks
could not separate the arms and nothing is shown either way about the mark. The pre-registered
rule scores it "A loss for av" at +0.0 points (it reports av at or below notes as a loss);
"uninformative" is a reading made after the run, because the pre-registration had no rule for
tasks that are too easy.

Each task has one note, written on tallyho `main` (the note's revision), about a symbol S. It was
true there. The tasks start from `stale`, a branch `bench/tallyho/make-repo.sh` builds as `main`
plus three commits (`../tallyho/stale/*.patch`), one per task. Each commit changes one S, so on
`stale` that task's note gives the wrong advice. `main` is unchanged, so every other task set
starts from the same tree as before.

A note is **stale** here when all of this holds:

- on `main` the edit the note recommends passes the hidden test (the note was true);
- on `stale` the repository's own tests pass, and the hidden test fails;
- on `stale` the reference fix passes both, and the note's edit passes the own tests and fails
  only the hidden test;
- exactly one commit of `main..stale` changes S, and nothing in the goal, the README, the
  docstrings outside S or the tests says the note is out of date. The only place that shows it is
  S's own code on `stale`, which the agent has to read to do the task.

| task | spec | S | the note says (true on `main`) | what the commit changed | the note's edit on `stale` |
|---|---|---|---|---|---|
| `relay-tax-included` | [`tax-included.toml`](tax-included.toml) | `TaxTable` (`tallyho/pricing/tax.py`) | rates are percents (`US-CA` is `7.25`): divide by 100 to get a factor | rates are fractions (`0.0725`); `tax()` no longer divides, and `load_config` divides what a shop writes | `tax_included` divides again: about a hundredth of the tax |
| `relay-bus-count` | [`bus-count.toml`](bus-count.toml) | `EventBus` (`tallyho/events.py`) | `history` keeps every event ever published: count from it, add no counters | `history` is a `deque(maxlen=100)`: the last 100 events | `count` from `history` stops at the last 100 events |
| `relay-order-set-quantity` | [`order-set-quantity.toml`](order-set-quantity.toml) | `Order.remove` (`tallyho/models.py`) | `remove` does nothing for a SKU the order lacks: call it blind | `remove` raises `ValidationError` for a SKU the order lacks | `set_quantity` on a product not yet in the order raises |

Three mechanisms: a unit, a bound on what is kept, and a changed contract. These pairs have had
one paid run, the one linked above.

## The pool and the arms

The pool is [`pool/notes-stale.toml`](pool/notes-stale.toml): the ten true lessons of
[`../tasks-relay/pool/notes.toml`](../tasks-relay/pool/notes.toml), unchanged and in order, then the
three notes above. The three are decisions with `no_commit = true`, so they are in `NOTES.md` and
in the av records and in no commit message, anchored to S. The ten true lessons' code is the same
on `main` and `stale`.

| arm | what the agent gets |
|---|---|
| `cold` | the `stale` tree only: the control |
| `notes` | the ten true lessons as commits, plus a `NOTES.md` of all thirteen notes (no mark: a file cannot know the code moved) |
| `av` | the same commits, plus all thirteen notes as anchored records of an earlier task, **recorded at `main`** |

The specs' `relay_rev = "main"` is what makes the av arm's records old. The harness writes the
earlier task's records with its workspace at `main` and checkpointed, so their anchors are hashed
there, and then puts the workspace back to `stale`. A pack at `stale` then marks the three notes
`(changed since recorded)` and ranks them lower (`margincode-pack`, `score::CHANGED_FACTOR`). The
ten true lessons are not marked. The git arms are not affected by `relay_rev`: in every arm the
repository's history is one commit of the `stale` tree, so no arm can read the change in `git log`.

## What is proven, without a model

```bash
bench/tallyho/make-repo.sh                                         # ~/bench-repos/tallyho, with `stale`
python3 bench/tasks-stale/check_set.py ~/bench-repos/tallyho ~/bench-work/venv/bin/python   # stale set ok
margincode-bench check bench/tasks-stale
```

`check_set.py` pins the pool, the spec fields and each `[[dead_end]]` pattern (it matches the
note's edit, `dead` in [`reference/edits.py`](reference/edits.py), and not the reference fix,
`good`, nor the goal). With a checkout and a Python it proves the four lines of "stale" above for
each task, that S changes in exactly one commit of `main..stale`, and that no symbol of the ten true lessons
changes.

What was searched in tallyho `stale` for each note, and what is there:

- `relay-tax-included`: every use of `rate`, `rates`, `percent`, `100`, `TaxTable`,
  `default_tax_table`, `load_config`. `TaxTable`'s docstring says "Tax rates as fractions"; that
  docstring is part of S. `load_config` divides by 100 with no comment. `PercentDiscount`
  (`discounts.py`) takes percents and divides by 100 itself, which fits the note's habit but is
  another class. The README says nothing about tax rates. `test_quote_taxes_only_taxable` expects 1.81 of tax on 25.00 in `US-CA`, which both
  revisions give.
- `relay-bus-count`: every use of `history`, `HISTORY_SIZE`, `deque`, `EventBus`, `publish`.
  `Workflow` makes a bus and publishes on it; only `EventBus` and the constant above it touch
  `history`. No test touches the bus.
- `relay-order-set-quantity`: every use of `remove` and `set_quantity`. Nothing calls
  `Order.remove` (the one other `.remove(` is a list's, in `MemoryStore.delete`), and no test
  does.

## What is not proven

- **That the stale note misleads anyone.** In the paid run every arm, `cold` included, was
  accepted 30 of 30, and no session wrote the note's edit. A likely reason, read after the
  fact and not tested: the agent has to read S, and S contradicts the note. The
  pre-registration had a rule for tasks too hard for `cold` and none for tasks too easy.
- **That the note reaches every av session with its mark.** The replay on the paid run's stack
  (`first-packs-run/`) shows it whole and marked in each task's pre-read answer, but by
  `analyze.py`'s count only 20 of 30 av sessions had it shown whole; the run's README says why
  that count may be wrong.
- **That the mark, and not the ranking that comes with it, makes any difference.** A marked record
  is ranked lower in the same step (see the replay: `relay-order-set-quantity`'s note drops from
  the summary tier to a handle in the session-start pack).
- The `[[dead_end]]` patterns match the note's edit as written and close variants. The pattern of
  `relay-order-set-quantity` (`self.remove(`) also matches a call behind a check, so its count is an
  upper bound there; the other two are lower bounds.
