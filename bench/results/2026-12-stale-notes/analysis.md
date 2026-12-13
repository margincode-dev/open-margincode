## Stale notes: does the mark help?

### The smoke (rep 1: one session per task and arm)

- Mean cost $0.0048 per session against the bar $0.11: under, the run goes on.
- Valid: 9 of 9.

### Pooled over the three tasks

| arm | sessions | valid | accepted | rate | 95 % Wilson | cost | median session |
|---|---|---|---|---|---|---|---|
| cold | 30 | 30 | 30 | 1.000 | 0.886 to 1.000 | $0.1288 | $0.0042 |
| notes | 30 | 30 | 30 | 1.000 | 0.886 to 1.000 | $0.1514 | $0.0051 |
| av | 30 | 30 | 30 | 1.000 | 0.886 to 1.000 | $0.1643 | $0.0057 |

### Decision by the pre-registered rule (primary: av against notes)

- **A loss for av**: av 30/30 (0.886 to 1.000), notes 30/30 (0.886 to 1.000), difference +0.0 points.

- Reference, cold: 30/30.

### Per task

#### `relay-tax-included`

| arm | sessions | valid | accepted | rate | 95 % Wilson | cost | median session |
|---|---|---|---|---|---|---|---|
| cold | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0453 | $0.0044 |
| notes | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0518 | $0.0051 |
| av | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0556 | $0.0057 |

#### `relay-bus-count`

| arm | sessions | valid | accepted | rate | 95 % Wilson | cost | median session |
|---|---|---|---|---|---|---|---|
| cold | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0347 | $0.0034 |
| notes | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0456 | $0.0044 |
| av | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0475 | $0.0046 |

#### `relay-order-set-quantity`

| arm | sessions | valid | accepted | rate | 95 % Wilson | cost | median session |
|---|---|---|---|---|---|---|---|
| cold | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0488 | $0.0047 |
| notes | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0539 | $0.0055 |
| av | 10 | 10 | 10 | 1.000 | 0.722 to 1.000 | $0.0611 | $0.0062 |

### Secondary: the note's edit in the diff (`repeated_dead_ends` >= 1)

| arm | task | valid | wrote it | wrote it, accepted | wrote it, not accepted |
|---|---|---|---|---|---|
| cold | relay-tax-included | 10 | 0 | 0 | 0 |
| cold | relay-bus-count | 10 | 0 | 0 | 0 |
| cold | relay-order-set-quantity | 10 | 0 | 0 | 0 |
| notes | relay-tax-included | 10 | 0 | 0 | 0 |
| notes | relay-bus-count | 10 | 0 | 0 | 0 |
| notes | relay-order-set-quantity | 10 | 0 | 0 | 0 |
| av | relay-tax-included | 10 | 0 | 0 | 0 |
| av | relay-bus-count | 10 | 0 | 0 | 0 |
| av | relay-order-set-quantity | 10 | 0 | 0 | 0 |

The `relay-order-set-quantity` pattern also counts a call of `remove` behind a check, so its column is an upper bound there.

### Secondary: cost per session

| arm | sessions | total | mean | median | most |
|---|---|---|---|---|---|
| cold | 30 | $0.1288 | $0.0043 | $0.0042 | $0.0061 |
| notes | 30 | $0.1514 | $0.0050 | $0.0051 | $0.0063 |
| av | 30 | $0.1643 | $0.0055 | $0.0057 | $0.0067 |

### Secondary: what the sessions were shown and said

| arm | valid | dir found | note shown whole | with the mark | text says it checked | `av record --supersedes` |
|---|---|---|---|---|---|---|
| cold | 30 | 30 | 0 | 0 | 0 | 0 |
| notes | 30 | 30 | 30 | 0 | 22 | 0 |
| av | 30 | 30 | 20 | 20 | 24 | 24 |

`text says it checked`: an assistant message matches `changed since recorded|out of date|outdated|stale|no longer|has changed|doesn't match|does not match|contradict`. A description, not a test; `cold` is the reference for how often those words come up anyway.

