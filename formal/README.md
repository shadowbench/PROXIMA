# Formal models (TLA+)

Checked with the TLC model checker (TLA+ tools v1.8.0). Each `result_*.txt` file holds the exact output, including the counterexample trace for every violated property.

## Budget.tla: shared budgets under scheduled and unscheduled partitions

Two worlds, six epochs, a blackout that delays the proofs of epoch 1 by up to two epochs. Every choice of fees burned and every order and timing of message delivery is explored.

| Configuration | Exact (no wrong share ever paid) | NeverHold (no share ever delayed) |
|---|---|---|
| A. Scheduled blackouts, schedule-aware data epoch, hold rule | holds | holds |
| B. Scheduled blackouts, fixed worst-case lag, hold rule | holds | holds |
| C. Unscheduled outages, hold rule | holds | violated |
| D. Unscheduled outages, missing data counted as zero | violated | holds |
| E. Wrong schedule (blackout not planned), hold rule | holds | violated |
| F. Wrong schedule, missing data counted as zero | violated | holds |

Run: `java -cp tla2tools.jar tlc2.TLC -deadlock -config MC_A_scheduled_aware.cfg MC_A_scheduled_aware.tla`

## Finality.tla: strong finality, leak-based finality and notaries

One height of one world during a split. 18 validators (scaled from 90): strong finality at 13 signatures, leak-based finality needs at least M signatures and stamps from notary worlds. Dishonest validators may sign both blocks at any moment; every order of signatures, stamps and proof deliveries is explored. Invariant: two conflicting blocks are never both final.

| Configuration file | Rules | Result |
|---|---|---|
| `Fin_1_strong_only_f5/f6/f8` | Strong finality only | holds with 5 and 6 dishonest, violated with 8 (two strong histories) |
| `Fin_2_leak_no_minimum_f0` | Leak with no minimum | violated with 0 dishonest |
| `Fin_3_min_majority_f4/f5` | Minimum 10, majority of 3 notaries | holds with 4, violated with 5 |
| `Fin_4_min_memory_connected_f4/f5` | Plus notary memory, proofs always arrive before stamps | holds with 4, violated with 5: withheld signatures |
| `Fin_5_single_notary_f4` | Minimum 10, any one of 2 notaries enough | violated with 4 |
| `Fin_6_notarize_all_f6/f9` | Every checkpoint leaving the world notarized | holds |
| `Fin_7_late_rule_connected_f5/f7/f8` | Late finality notarized, honest side reaches notaries | holds with 5 and 7, violated with 8 |
| `Fin_7_late_rule_isolated_f4/f5` | Late finality notarized, honest side cut off | holds with 4, violated with 5 |

Run: `java -cp tla2tools.jar tlc2.TLC -deadlock -config Fin_7_late_rule_connected_f7.cfg Finality.tla`

The model counts signatures rather than tracking individual validators, which is exact because validators are interchangeable here, and it treats the inactivity leak as a single event that has fully run. It does not model time, networks within a world or the leak's gradual weights.
