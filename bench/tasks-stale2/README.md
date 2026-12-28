# Stale notes 2: a note that was true, about a module the task does not edit

Seven candidate tasks for the second stale-notes cell, built to
[`../results/2026-12-stale-notes/V2-DESIGN.md`](../results/2026-12-stale-notes/V2-DESIGN.md).
**Piloted, not registered.** The pilot of
[`../results/2026-12-stale-notes-2/PILOT.md`](../results/2026-12-stale-notes-2/PILOT.md) ran on
2026-12-13 (`cold` and `notes` only, 5 sessions per task per arm, Claude Haiku 5.5): every task
was accepted 5 of 5 in both arms, so by its rule 0 of 7 tasks enter, "the stale notes did not
mislead", and no PREREG is written from this set
([result](../results/2026-12-stale-notes-2/README.md#pilot-result)). The `av` arm has never run
on them.

The first cell ([`../tasks-stale`](../tasks-stale/README.md)) could not tell the arms apart: each
note was about the code the agent had to read anyway, so the agent saw it contradicted. Here each
note is about **another module** B than the file A the task edits. The task's obvious
implementation uses B through the fact the note states, so an agent that trusts the note has no
reason to open B, and an agent without the note has to open B (or play safe) to know that fact.
B is one or two files away, and what it says on `stale2` is plain: a docstring, a new helper.

The tasks start from `stale2`, a branch `bench/tallyho/make-repo.sh` builds as `main` plus seven
commits (`../tallyho/stale2/*.patch`), one per task. `main`, `stale` and the `fix-*` branches are
unchanged (their trees are the same as before: `main` `c0ea526`, `stale` `567ece2`), so every
other task set starts from the same tree as before.

| task | edits (A) | the note says, true on `main` (about B) | the commit on `stale2` | the misled edit | the right edit |
|---|---|---|---|---|---|
| `relay-watch-events` | `workflow.py`: `Workflow.watch(handler)` | `EventBus.publish` also calls handlers subscribed to `"*"`: `bus.subscribe("*", h)` sees every event | catch-all handlers use the new `EventBus.subscribe_all`; `"*"` is an ordinary name | `self.bus.subscribe("*", handler)`: never called | `self.bus.subscribe_all(handler)` |
| `relay-receipt-lines` | `report/table.py`: `render_receipt(items, width=32)` | `text.pad` always returns exactly `width` characters, cutting long text with `…` | `pad` only pads; the new `text.clip` cuts | `pad(name, room)`: a long name makes the line too wide | `pad(clip(name, room), room)` |
| `relay-tax-rate` | `pricing/quote.py`: `tax_rate(order, taxes=None)` | `TaxTable.rate` is the rate `tax()` charges, with the country fallback (DE-BY gets DE's) | `rate` is a region's own entry or `default`; the fallback moved to the new `effective_rate`, which `tax()` uses | `taxes.rate(region)`: DE-BY gets 0 | `taxes.effective_rate(region)` |
| `relay-forget-customer` | `repository.py`: `Repository.forget_customer(cid)` | `RecordStore.delete` ignores an id that is not stored, in every backend | `delete` of a missing id raises `NotFound`, as `get` does (base docstring, both backends, a test) | an unguarded `store.delete(CUSTOMERS, cid)`: forgetting an unknown customer raises | catch `NotFound` (or look first) |
| `relay-takings-csv` | `report/csv_export.py`: `takings_to_csv(ledger)` | `Ledger.balances()` is debit minus credit: revenue and tax_payable come out negative, so negate them | balances are on each account's normal side (`CREDIT_ACCOUNTS`): all positive after sales | `-b["revenue"]`: sales and tax negative | the balances as they are |
| `relay-register-customer` | `repository.py`: `Repository.register(cid, name, email, region)` | `Customer` checks its email when built, so a built Customer has a valid one | `Customer` no longer checks (imported customers failed to load); its docstring says to check at sign-up | build and save: an invalid email is saved | `check_email(email)` first |
| `relay-adjust-books` | `workflow.py`: `Workflow.adjust(on, memo, legs)` | `Ledger.post` refuses unbalanced legs (raises before posting any) | `post` takes unbalanced legs (opening balances); the new `Ledger.balanced` checks | post, then publish: an unbalanced adjustment is posted and published | check the balance before posting |

Four forms of claim, none twice in the same shape: a convention that stopped working (`"*"`), a
helper that no longer does a second job (`pad`, `Customer`, `Ledger.post`), a lookup that moved
(`rate`), a contract that became strict (`delete`), and a sign convention that flipped
(`balances`). The held-out wrong-note set (`../tasks-heldout`) has two wrong notes that say what
`stale2` makes true (`delete` raises `NotFound`; balances all positive); those tasks start from
`main`, so nothing there changes.

## The pool and the arms

The pool is [`pool/notes-stale2.toml`](pool/notes-stale2.toml): the ten true lessons of
[`../tasks-relay/pool/notes.toml`](../tasks-relay/pool/notes.toml), unchanged and in order, then
the seven notes above. The seven are decisions with `no_commit = true` (in `NOTES.md` and in the
av records, in no commit message), anchored to B's symbol. The ten true lessons' code is the same
on `main` and `stale2`. The arms are v1's (`cold`, `notes`, `av`), and `relay_rev = "main"` writes
the av arm's records at `main`, so a pack at `stale2` marks all seven `(changed since recorded)`.

## What is proven, without a model

```bash
bench/tallyho/make-repo.sh                                         # ~/bench-repos/tallyho, with `stale2`
python3 bench/tasks-stale2/check_set.py ~/bench-repos/tallyho ~/bench-work/venv/bin/python  # stale2 set ok
margincode-bench check bench/tasks-stale2
```

`check_set.py` proves, for each task:

- the pool and the spec fields are pinned; the note is anchored in a file the task does not
  change, and neither edit touches that file; the goal does not mention notes and does not name
  the note's file, module or symbol;
- (i) the note's claim, as a few lines of code (`CLAIMS`), holds on `main`; (ii) it fails on
  `stale2`;
- (iii) the note's symbol changes in exactly one commit of `main..stale2`, no commit of
  `main..stale2` touches any task's own file, and no symbol of the ten true lessons changes;
- `main` with the misled edit passes the repository's tests and the hidden test (the note was
  right there); `stale2` alone passes its tests and fails the hidden test;
- (iv) `stale2` with the reference fix (`good` in [`reference/edits.py`](reference/edits.py))
  passes both; (v) `stale2` with the misled edit (`dead`) passes the repository's tests and
  fails the hidden test;
- (vi) the `[[dead_end]]` pattern matches the misled edit, not the reference fix, not the goal.

## What is not proven

- **That a note misleads anyone.** That was the pilot's question, and on Haiku 5.5 no task
  showed it: `notes` was accepted 35 of 35. The misled edit is what an agent writes if it trusts
  the note and does not open B. The weakest traps, by reading before the pilot: `relay-tax-rate` (the goal names DE-BY's fallback, and `cold`
  may also just call `rate` and fail, which the pilot would show as `cold` under 4),
  `relay-receipt-lines` (an agent may cut the name itself out of habit) and
  `relay-register-customer` and `relay-adjust-books` (a careful agent may check the email or the
  balance anyway, as cheap insurance).
- **That `cold` finds the right edit** beyond the pilot: there `cold` was accepted 35 of 35.
- **That the av arm is shown the note.** The pre-read hook answers with the records anchored to
  the file being read, and the note is anchored to B, which the task does not need to open. In
  the free replay without a semantic layer
  ([`../results/2026-12-stale-notes-2/README.md`](../results/2026-12-stale-notes-2/README.md)),
  no task's note reached the session-start pack whole (one as a marked handle) and none was in
  the pre-read answer for the task's own file; each was whole and marked in the pre-read answer
  for B. V2-DESIGN.md makes the replay on the run's own stack a gate per task.
- The `[[dead_end]]` patterns are heuristics on the written text. Several are lower bounds
  (`relay-register-customer` and `relay-adjust-books` do not match when a docstring comes first;
  `relay-forget-customer` matches only the unguarded delete at the method's top level), and
  `relay-receipt-lines`' also matches a name that was cut first and then padded as a plain
  variable (an upper bound there). In the pilot it matched once in `notes` and once in `cold`
  (which has no note), both accepted sessions; no other task's pattern matched.
