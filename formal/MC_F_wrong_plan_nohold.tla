---- MODULE MC_F_wrong_plan_nohold ----
EXTENDS Budget
Dval == [d \in 0..5 |-> <<0, 2, 0, 0, 0, 0>>[d+1]]
DPlanval == [d \in 0..5 |-> <<0, 0, 0, 0, 0, 0>>[d+1]]
====
