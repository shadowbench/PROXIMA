# Formal model (TLA+)

`Budget.tla` models how worlds agree on each epoch's activity share when they cannot always talk. The TLC model checker explores every choice of fees burned and every order and timing of message delivery allowed by each configuration (two worlds, six epochs, a blackout that delays the proofs of epoch 1 by up to two epochs).

| Configuration | Exact (no wrong share ever paid) | NeverHold (no share ever delayed) |
|---|---|---|
| A. Scheduled blackouts, schedule-aware data epoch, hold rule | holds | holds |
| B. Scheduled blackouts, fixed worst-case lag, hold rule | holds | holds |
| C. Unscheduled outages, hold rule | holds | violated |
| D. Unscheduled outages, missing data counted as zero | violated | holds |
| E. Wrong schedule (blackout not planned), hold rule | holds | violated |
| F. Wrong schedule, missing data counted as zero | violated | holds |

Run: `java -cp tla2tools.jar tlc2.TLC -deadlock -config MC_A_scheduled_aware.cfg MC_A_scheduled_aware.tla` (TLA+ tools v1.8.0). The `result_*.txt` files hold the exact output, including the counterexample traces for C to F.
