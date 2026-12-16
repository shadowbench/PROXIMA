------------------------------ MODULE Finality ------------------------------
(***************************************************************************)
(* Proxima: finality of one world's chain at one height, during a split.  *)
(*                                                                         *)
(* N validators, F of them Byzantine. Two conflicting blocks A and B       *)
(* compete for the same height. An honest validator signs at most one of  *)
(* them; a Byzantine validator may sign both, at any moment it chooses.   *)
(* Validators are symmetric, so the model only counts signatures.         *)
(*                                                                         *)
(* Strong finality: at least Q signatures.                                 *)
(* Leak-based finality: the inactivity leak has removed the weight of the *)
(* absent side (worst case: the leak has fully run), and the block has at *)
(* least M signatures from the full pool; it then needs stamps from       *)
(* notaries on other worlds. Each notary stamps at most one checkpoint    *)
(* for this height: the first request it accepts.                         *)
(* Notary memory: a notary refuses to stamp a block if it has received a  *)
(* strong-finality proof of the conflicting block.                        *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS N, F, Q, M,
          Notaries,          \* the notary worlds
          NeedMajority,      \* TRUE: a majority of notaries must stamp; FALSE: one is enough
          Memory,            \* notary memory on/off
          Connected,         \* can strong-finality proofs reach the notaries?
          NotarizeAll,       \* TRUE: every checkpoint that leaves the world, strong or not, needs stamps
          LateRule,          \* TRUE: strong finality reached after the leak has run also needs notary stamps
          ProofsFirst        \* TRUE: a strong proof always reaches every notary before any stamp (best case for memory)

VARIABLES hA, hB,            \* honest signatures on A and on B
          bA, bB,            \* Byzantine signatures on A and on B
          stamp,             \* stamp[n] \in {"none", "A", "B"}
          know,              \* know[n] \subseteq {"A", "B"}: strong proofs received
          leaked,            \* the inactivity leak has fully run for this height
          early              \* blocks that were strongly final before the leak ran

vars == <<hA, hB, bA, bB, stamp, know, leaked, early>>
Blocks == {"A", "B"}
Other(x) == IF x = "A" THEN "B" ELSE "A"
Sig(x) == IF x = "A" THEN hA + bA ELSE hB + bB

Strong(x) == Sig(x) >= Q
LeakOK(x) == Sig(x) >= M
Stamps(x) == Cardinality({n \in Notaries : stamp[n] = x})
Need == IF NeedMajority THEN Cardinality(Notaries) \div 2 + 1 ELSE 1
Notarized(x) == Stamps(x) >= Need

\* Final as other worlds see it.
Final(x) == IF NotarizeAll THEN Notarized(x)
            ELSE IF LateRule THEN x \in early \/ Notarized(x)
            ELSE Strong(x) \/ (LeakOK(x) /\ Notarized(x))

Init == hA = 0 /\ hB = 0 /\ bA = 0 /\ bB = 0
        /\ stamp = [n \in Notaries |-> "none"]
        /\ know  = [n \in Notaries |-> {}]
        /\ leaked = FALSE /\ early = {}

HonestSignA == hA + hB < N - F /\ hA' = hA + 1 /\ UNCHANGED <<hB, bA, bB, stamp, know, leaked, early>>
HonestSignB == hA + hB < N - F /\ hB' = hB + 1 /\ UNCHANGED <<hA, bA, bB, stamp, know, leaked, early>>
ByzSignA == bA < F /\ bA' = bA + 1 /\ UNCHANGED <<hA, hB, bB, stamp, know, leaked, early>>
ByzSignB == bB < F /\ bB' = bB + 1 /\ UNCHANGED <<hA, hB, bA, stamp, know, leaked, early>>

\* The inactivity leak runs its course (weeks in reality; strong finality normally takes minutes).
LeakRuns == ~leaked /\ leaked' = TRUE /\ early' = {x \in Blocks : Strong(x)}
            /\ UNCHANGED <<hA, hB, bA, bB, stamp, know>>

Deliver(n, x) ==
  /\ Connected /\ Strong(x) /\ x \notin know[n]
  /\ know' = [know EXCEPT ![n] = @ \cup {x}]
  /\ UNCHANGED <<hA, hB, bA, bB, stamp, leaked, early>>

Stamp(n, x) ==
  /\ stamp[n] = "none"
  /\ IF NotarizeAll THEN Strong(x) \/ LeakOK(x)
     ELSE IF LateRule THEN (leaked /\ LeakOK(x)) \/ (leaked /\ Strong(x) /\ x \notin early)
     ELSE LeakOK(x)
  /\ Memory => Other(x) \notin know[n]
  /\ (ProofsFirst /\ Connected) => \A y \in Blocks : Strong(y) => y \in know[n]
  /\ stamp' = [stamp EXCEPT ![n] = x]
  /\ UNCHANGED <<hA, hB, bA, bB, know, leaked, early>>

Next == HonestSignA \/ HonestSignB \/ ByzSignA \/ ByzSignB \/ LeakRuns
        \/ \E n \in Notaries, x \in Blocks : Deliver(n, x) \/ Stamp(n, x)

Spec == Init /\ [][Next]_vars

Safety == ~(Final("A") /\ Final("B"))
=============================================================================
