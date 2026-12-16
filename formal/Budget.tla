------------------------------- MODULE Budget -------------------------------
(***************************************************************************)
(* Proxima: shared issuance budgets between worlds that cannot always talk. *)
(*                                                                         *)
(* Time runs in epochs 0..T-1. During each epoch every world burns some    *)
(* fees (chosen freely by the model checker). At the end of the epoch it   *)
(* posts a proof of its burns; the proof reaches each other world after a  *)
(* delay. In the scheduled model, the proof of epoch d is guaranteed to    *)
(* arrive within D[d] epochs (D is known in advance, like a conjunction).  *)
(* In the unscheduled model, there is no guarantee at all.                 *)
(*                                                                         *)
(* At the start of each epoch e, every world must decide its activity      *)
(* share for e, computed from the burns of an earlier "data epoch".        *)
(* It either computes it at once, or (Hold rule) holds it until the data   *)
(* arrives. The checker explores every choice of burns and every order and *)
(* timing of message delivery allowed by the model.                        *)
(***************************************************************************)
EXTENDS Integers, FiniteSets

CONSTANTS W,             \* the worlds
          T,             \* number of epochs explored
          D,             \* D[d]: max delay, in epochs, for proofs of epoch d (scheduled model)
          DMax,          \* the largest value in D
          DPlan,         \* the schedule the protocol believes (normally equal to D)
          DPlanMax,      \* the largest value in DPlan
          Pool,          \* activity pool shared each epoch
          Unscheduled,   \* TRUE: deliveries have no deadline
          Hold,          \* TRUE: missing data -> hold the share; FALSE: count it as zero
          ScheduleAware  \* TRUE: use the freshest data certain to have arrived, from the known schedule

VARIABLES clock, burns, known, paid, held

vars == <<clock, burns, known, paid, held>>
Epochs == 0..(T-1)
NONE == 99

Max(S) == CHOOSE x \in S : \A y \in S : x >= y
Min2(a, b) == IF a < b THEN a ELSE b

RECURSIVE SumOver(_, _)
SumOver(S, f) == IF S = {} THEN 0 ELSE LET x == CHOOSE y \in S : TRUE IN f[x] + SumOver(S \ {x}, f)

\* Which epoch's data decides the budget of epoch e (-1 = genesis rule).
DataEpoch(e) ==
  IF ScheduleAware
  THEN LET C == {d \in 0..(e-1) : d + 1 + DPlan[d] <= e} IN IF C = {} THEN -1 ELSE Max(C)
  ELSE IF e - (DPlanMax + 1) >= 0 THEN e - (DPlanMax + 1) ELSE -1

\* Activity share of world w computed from a vector of burns b.
Share(w, b) ==
  LET total == SumOver(W, b) IN
  IF total = 0 THEN 0 ELSE Min2((Pool * b[w]) \div total, b[w])

\* The true share, with full information.
Oracle(w, e) ==
  LET d == DataEpoch(e) IN
  IF d < 0 THEN Pool \div Cardinality(W) ELSE Share(w, [x \in W |-> burns[x][d]])

Posted(src, d) == clock > d
Has(w, src, d) == src = w \/ known[w][src][d]
DataReady(w, e) == LET d == DataEpoch(e) IN d < 0 \/ \A src \in W : Has(w, src, d)

\* What world w computes from what it has: missing proofs count as zero.
Local(w, e) ==
  LET d == DataEpoch(e) IN
  IF d < 0 THEN Pool \div Cardinality(W)
  ELSE Share(w, [x \in W |-> IF Has(w, x, d) THEN burns[x][d] ELSE 0])

Due(e) == \A w \in W, src \in W, d \in Epochs :
            (src # w /\ d < e /\ d + 1 + D[d] <= e) => known[w][src][d]

Init ==
  /\ clock = 0
  /\ burns = [w \in W |-> [d \in Epochs |-> 0]]
  /\ known = [w \in W |-> [s \in W |-> [d \in Epochs |-> FALSE]]]
  /\ paid  = [w \in W |-> [e \in Epochs |-> NONE]]
  /\ held  = [w \in W |-> [e \in Epochs |-> FALSE]]

Deliver(w, src, d) ==
  /\ src # w /\ Posted(src, d) /\ ~known[w][src][d]
  /\ known' = [known EXCEPT ![w][src][d] = TRUE]
  /\ UNCHANGED <<clock, burns, paid, held>>

\* At the start of epoch e = clock, each world decides once.
Decide(w) ==
  /\ clock < T
  /\ paid[w][clock] = NONE /\ ~held[w][clock]
  /\ Unscheduled \/ Due(clock)          \* scheduled model: everything due has arrived
  /\ IF DataReady(w, clock)
       THEN /\ paid' = [paid EXCEPT ![w][clock] = Local(w, clock)] /\ UNCHANGED held
       ELSE IF Hold
              THEN /\ held' = [held EXCEPT ![w][clock] = TRUE] /\ UNCHANGED paid
              ELSE /\ paid' = [paid EXCEPT ![w][clock] = Local(w, clock)] /\ UNCHANGED held
  /\ UNCHANGED <<clock, burns, known>>

\* A held share is paid once, when its data has arrived.
Settle(w, e) ==
  /\ held[w][e] /\ DataReady(w, e)
  /\ paid' = [paid EXCEPT ![w][e] = Local(w, e)]
  /\ held' = [held EXCEPT ![w][e] = FALSE]
  /\ UNCHANGED <<clock, burns, known>>

\* The epoch ends: every world has decided; burns of the epoch are fixed.
Tick ==
  /\ clock < T
  /\ \A w \in W : paid[w][clock] # NONE \/ held[w][clock]
  /\ \E b \in [W -> {0, 1}] :
        burns' = [x \in W |-> [burns[x] EXCEPT ![clock] = b[x]]]
  /\ clock' = clock + 1
  /\ UNCHANGED <<known, paid, held>>

Next ==
  \/ \E w \in W, s \in W, d \in Epochs : Deliver(w, s, d)
  \/ \E w \in W : Decide(w)
  \/ \E w \in W, e \in Epochs : Settle(w, e)
  \/ Tick

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* Properties                                                              *)
(***************************************************************************)
\* Safety: every share ever paid is exactly the true share.
Exact == \A w \in W, e \in Epochs : paid[w][e] # NONE => paid[w][e] = Oracle(w, e)

\* Timeliness: no world ever has to hold a share.
NeverHold == \A w \in W, e \in Epochs : ~held[w][e]
=============================================================================
