---- MODULE MC_F_wrong_plan_nohold_TTrace_1797421022 ----
EXTENDS MC_F_wrong_plan_nohold, Sequences, TLCExt, Toolbox, Naturals, TLC

_expression ==
    LET MC_F_wrong_plan_nohold_TEExpression == INSTANCE MC_F_wrong_plan_nohold_TEExpression
    IN MC_F_wrong_plan_nohold_TEExpression!expression
----

_trace ==
    LET MC_F_wrong_plan_nohold_TETrace == INSTANCE MC_F_wrong_plan_nohold_TETrace
    IN MC_F_wrong_plan_nohold_TETrace!trace
----

_inv ==
    ~(
        TLCGet("level") = Len(_TETrace)
        /\
        known = ([Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]])
        /\
        held = ([Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)])
        /\
        paid = ([Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 1 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)])
        /\
        clock = (2)
        /\
        burns = ([Earth |-> (0 :> 0 @@ 1 :> 1 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 1 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)])
    )
----

_init ==
    /\ burns = _TETrace[1].burns
    /\ held = _TETrace[1].held
    /\ known = _TETrace[1].known
    /\ paid = _TETrace[1].paid
    /\ clock = _TETrace[1].clock
----

_next ==
    /\ \E i,j \in DOMAIN _TETrace:
        /\ \/ /\ j = i + 1
              /\ i = TLCGet("level")
        /\ burns  = _TETrace[i].burns
        /\ burns' = _TETrace[j].burns
        /\ held  = _TETrace[i].held
        /\ held' = _TETrace[j].held
        /\ known  = _TETrace[i].known
        /\ known' = _TETrace[j].known
        /\ paid  = _TETrace[i].paid
        /\ paid' = _TETrace[j].paid
        /\ clock  = _TETrace[i].clock
        /\ clock' = _TETrace[j].clock

\* Uncomment the ASSUME below to write the states of the error trace
\* to the given file in Json format. Note that you can pass any tuple
\* to `JsonSerialize`. For example, a sub-sequence of _TETrace.
    \* ASSUME
    \*     LET J == INSTANCE Json
    \*         IN J!JsonSerialize("MC_F_wrong_plan_nohold_TTrace_1797421022.json", _TETrace)

=============================================================================

 Note that you can extract this module `MC_F_wrong_plan_nohold_TEExpression`
  to a dedicated file to reuse `expression` (the module in the 
  dedicated `MC_F_wrong_plan_nohold_TEExpression.tla` file takes precedence 
  over the module `MC_F_wrong_plan_nohold_TEExpression` below).

---- MODULE MC_F_wrong_plan_nohold_TEExpression ----
EXTENDS MC_F_wrong_plan_nohold, Sequences, TLCExt, Toolbox, Naturals, TLC

expression == 
    [
        \* To hide variables of the `MC_F_wrong_plan_nohold` spec from the error trace,
        \* remove the variables below.  The trace will be written in the order
        \* of the fields of this record.
        burns |-> burns
        ,held |-> held
        ,known |-> known
        ,paid |-> paid
        ,clock |-> clock
        
        \* Put additional constant-, state-, and action-level expressions here:
        \* ,_stateNumber |-> _TEPosition
        \* ,_burnsUnchanged |-> burns = burns'
        
        \* Format the `burns` variable as Json value.
        \* ,_burnsJson |->
        \*     LET J == INSTANCE Json
        \*     IN J!ToJson(burns)
        
        \* Lastly, you may build expressions over arbitrary sets of states by
        \* leveraging the _TETrace operator.  For example, this is how to
        \* count the number of times a spec variable changed up to the current
        \* state in the trace.
        \* ,_burnsModCount |->
        \*     LET F[s \in DOMAIN _TETrace] ==
        \*         IF s = 1 THEN 0
        \*         ELSE IF _TETrace[s].burns # _TETrace[s-1].burns
        \*             THEN 1 + F[s-1] ELSE F[s-1]
        \*     IN F[_TEPosition - 1]
    ]

=============================================================================



Parsing and semantic processing can take forever if the trace below is long.
 In this case, it is advised to uncomment the module below to deserialize the
 trace from a generated binary file.

\*
\*---- MODULE MC_F_wrong_plan_nohold_TETrace ----
\*EXTENDS MC_F_wrong_plan_nohold, IOUtils, TLC
\*
\*trace == IODeserialize("MC_F_wrong_plan_nohold_TTrace_1797421022.bin", TRUE)
\*
\*=============================================================================
\*

---- MODULE MC_F_wrong_plan_nohold_TETrace ----
EXTENDS MC_F_wrong_plan_nohold, TLC

trace == 
    <<
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 99 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 99 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 0,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 99 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 0,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 0,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 1,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 1,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 1,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 99 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 1,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 1,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 2,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 1 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 1 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]]),
    ([known |-> [Earth |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)], Mars |-> [Earth |-> (0 :> TRUE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)]],held |-> [Earth |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE), Mars |-> (0 :> FALSE @@ 1 :> FALSE @@ 2 :> FALSE @@ 3 :> FALSE @@ 4 :> FALSE @@ 5 :> FALSE)],paid |-> [Earth |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 1 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99), Mars |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 99 @@ 3 :> 99 @@ 4 :> 99 @@ 5 :> 99)],clock |-> 2,burns |-> [Earth |-> (0 :> 0 @@ 1 :> 1 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0), Mars |-> (0 :> 0 @@ 1 :> 1 @@ 2 :> 0 @@ 3 :> 0 @@ 4 :> 0 @@ 5 :> 0)]])
    >>
----


=============================================================================

---- CONFIG MC_F_wrong_plan_nohold_TTrace_1797421022 ----
CONSTANTS
    W = { "Earth" , "Mars" }
    T = 6
    D <- Dval
    DMax = 2
    DPlan <- DPlanval
    DPlanMax = 0
    Pool = 1
    Unscheduled = FALSE
    Hold = FALSE
    ScheduleAware = TRUE

INVARIANT
    _inv

CHECK_DEADLOCK
    \* CHECK_DEADLOCK off because of PROPERTY or INVARIANT above.
    FALSE

INIT
    _init

NEXT
    _next

CONSTANT
    _TETrace <- _trace

ALIAS
    _expression
=============================================================================
\* Generated on Wed Dec 16 12:37:03 CET 2026