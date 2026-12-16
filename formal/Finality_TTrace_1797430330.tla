---- MODULE Finality_TTrace_1797430330 ----
EXTENDS Sequences, TLCExt, Toolbox, Finality, Naturals, TLC, Finality_TEConstants

_expression ==
    LET Finality_TEExpression == INSTANCE Finality_TEExpression
    IN Finality_TEExpression!expression
----

_trace ==
    LET Finality_TETrace == INSTANCE Finality_TETrace
    IN Finality_TETrace!trace
----

_inv ==
    ~(
        TLCGet("level") = Len(_TETrace)
        /\
        bB = (8)
        /\
        hA = (5)
        /\
        know = ((n1 :> {} @@ n2 :> {} @@ n3 :> {}))
        /\
        stamp = ((n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"))
        /\
        hB = (5)
        /\
        bA = (8)
    )
----

_init ==
    /\ hA = _TETrace[1].hA
    /\ hB = _TETrace[1].hB
    /\ bA = _TETrace[1].bA
    /\ bB = _TETrace[1].bB
    /\ know = _TETrace[1].know
    /\ stamp = _TETrace[1].stamp
----

_next ==
    /\ \E i,j \in DOMAIN _TETrace:
        /\ \/ /\ j = i + 1
              /\ i = TLCGet("level")
        /\ hA  = _TETrace[i].hA
        /\ hA' = _TETrace[j].hA
        /\ hB  = _TETrace[i].hB
        /\ hB' = _TETrace[j].hB
        /\ bA  = _TETrace[i].bA
        /\ bA' = _TETrace[j].bA
        /\ bB  = _TETrace[i].bB
        /\ bB' = _TETrace[j].bB
        /\ know  = _TETrace[i].know
        /\ know' = _TETrace[j].know
        /\ stamp  = _TETrace[i].stamp
        /\ stamp' = _TETrace[j].stamp

\* Uncomment the ASSUME below to write the states of the error trace
\* to the given file in Json format. Note that you can pass any tuple
\* to `JsonSerialize`. For example, a sub-sequence of _TETrace.
    \* ASSUME
    \*     LET J == INSTANCE Json
    \*         IN J!JsonSerialize("Finality_TTrace_1797430330.json", _TETrace)

=============================================================================

 Note that you can extract this module `Finality_TEExpression`
  to a dedicated file to reuse `expression` (the module in the 
  dedicated `Finality_TEExpression.tla` file takes precedence 
  over the module `Finality_TEExpression` below).

---- MODULE Finality_TEExpression ----
EXTENDS Sequences, TLCExt, Toolbox, Finality, Naturals, TLC, Finality_TEConstants

expression == 
    [
        \* To hide variables of the `Finality` spec from the error trace,
        \* remove the variables below.  The trace will be written in the order
        \* of the fields of this record.
        hA |-> hA
        ,hB |-> hB
        ,bA |-> bA
        ,bB |-> bB
        ,know |-> know
        ,stamp |-> stamp
        
        \* Put additional constant-, state-, and action-level expressions here:
        \* ,_stateNumber |-> _TEPosition
        \* ,_hAUnchanged |-> hA = hA'
        
        \* Format the `hA` variable as Json value.
        \* ,_hAJson |->
        \*     LET J == INSTANCE Json
        \*     IN J!ToJson(hA)
        
        \* Lastly, you may build expressions over arbitrary sets of states by
        \* leveraging the _TETrace operator.  For example, this is how to
        \* count the number of times a spec variable changed up to the current
        \* state in the trace.
        \* ,_hAModCount |->
        \*     LET F[s \in DOMAIN _TETrace] ==
        \*         IF s = 1 THEN 0
        \*         ELSE IF _TETrace[s].hA # _TETrace[s-1].hA
        \*             THEN 1 + F[s-1] ELSE F[s-1]
        \*     IN F[_TEPosition - 1]
    ]

=============================================================================



Parsing and semantic processing can take forever if the trace below is long.
 In this case, it is advised to uncomment the module below to deserialize the
 trace from a generated binary file.

\*
\*---- MODULE Finality_TETrace ----
\*EXTENDS IOUtils, Finality, TLC, Finality_TEConstants
\*
\*trace == IODeserialize("Finality_TTrace_1797430330.bin", TRUE)
\*
\*=============================================================================
\*

---- MODULE Finality_TETrace ----
EXTENDS Finality, TLC, Finality_TEConstants

trace == 
    <<
    ([bB |-> 0,hA |-> 0,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 0,bA |-> 0]),
    ([bB |-> 0,hA |-> 1,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 0,bA |-> 0]),
    ([bB |-> 0,hA |-> 2,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 0,bA |-> 0]),
    ([bB |-> 0,hA |-> 3,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 0,bA |-> 0]),
    ([bB |-> 0,hA |-> 4,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 0,bA |-> 0]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 0,bA |-> 0]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 1,bA |-> 0]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 2,bA |-> 0]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 3,bA |-> 0]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 4,bA |-> 0]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 0]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 1]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 2]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 3]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 4]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 5]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 6]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 7]),
    ([bB |-> 0,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8]),
    ([bB |-> 1,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8]),
    ([bB |-> 2,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8]),
    ([bB |-> 3,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8]),
    ([bB |-> 4,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8]),
    ([bB |-> 5,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8]),
    ([bB |-> 6,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8]),
    ([bB |-> 7,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8]),
    ([bB |-> 8,hA |-> 5,know |-> (n1 :> {} @@ n2 :> {} @@ n3 :> {}),stamp |-> (n1 :> "none" @@ n2 :> "none" @@ n3 :> "none"),hB |-> 5,bA |-> 8])
    >>
----


=============================================================================

---- MODULE Finality_TEConstants ----
EXTENDS Finality

CONSTANTS n1, n2, n3

=============================================================================

---- CONFIG Finality_TTrace_1797430330 ----
CONSTANTS
    N = 18
    F = 8
    Q = 13
    M = 19
    Notaries = { n1 , n2 , n3 }
    n1 = n1
    n2 = n2
    n3 = n3
    NeedMajority = TRUE
    Memory = FALSE
    Connected = FALSE
    NotarizeAll = FALSE
    ProofsFirst = FALSE
    n1 = n1
    n3 = n3
    n2 = n2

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
\* Generated on Wed Dec 16 15:12:10 CET 2026