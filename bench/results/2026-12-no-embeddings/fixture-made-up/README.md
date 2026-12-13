# Made-up fixture: not a result

Every row here is invented to exercise `../analyze.py`: the task names (`relay-t00` to
`relay-t09`), the tiers, the latencies and the waits mean nothing. Each of the eight cells is
built to hit one branch of PREREG.md's rule or of the checks: E − K = +1, +3, +2 (the boundary),
−2 (the boundary), −1; an E cell whose rows say the daemon had no semantic layer; an E cell with
nine tasks; an E cell left out (not run). One E run (original, anchored, N 500) has hook packs
degraded `semantic`, so its cell is flagged; one K run (original, anchored, N 0) has a hook pack
degraded for another reason, counted but not flagged. `check.sh` runs the analyzer on it and
diffs the output with `expected.txt`.
