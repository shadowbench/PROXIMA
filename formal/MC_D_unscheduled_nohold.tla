---- MODULE MC_D_unscheduled_nohold ----
EXTENDS Budget
Dval == [d \in 0..5 |-> <<0, 2, 0, 0, 0, 0>>[d+1]]
DPlanval == [d \in 0..5 |-> <<0, 2, 0, 0, 0, 0>>[d+1]]
====
