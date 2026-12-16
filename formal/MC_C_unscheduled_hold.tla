---- MODULE MC_C_unscheduled_hold ----
EXTENDS Budget
Dval == [d \in 0..5 |-> <<0, 2, 0, 0, 0, 0>>[d+1]]
DPlanval == [d \in 0..5 |-> <<0, 2, 0, 0, 0, 0>>[d+1]]
====
