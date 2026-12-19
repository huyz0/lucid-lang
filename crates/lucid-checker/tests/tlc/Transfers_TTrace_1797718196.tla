---- MODULE Transfers_TTrace_1797718196 ----
EXTENDS Sequences, TLCExt, Toolbox, Transfers, Naturals, TLC

_expression ==
    LET Transfers_TEExpression == INSTANCE Transfers_TEExpression
    IN Transfers_TEExpression!expression
----

_trace ==
    LET Transfers_TETrace == INSTANCE Transfers_TETrace
    IN Transfers_TETrace!trace
----

_inv ==
    ~(
        TLCGet("level") = Len(_TETrace)
        /\
        a = (<<50, 50>>)
        /\
        b = (<<50, 60>>)
        /\
        pc = (<<"done", "done">>)
        /\
        bob = (70)
        /\
        alice = (40)
    )
----

_init ==
    /\ alice = _TETrace[1].alice
    /\ a = _TETrace[1].a
    /\ b = _TETrace[1].b
    /\ bob = _TETrace[1].bob
    /\ pc = _TETrace[1].pc
----

_next ==
    /\ \E i,j \in DOMAIN _TETrace:
        /\ \/ /\ j = i + 1
              /\ i = TLCGet("level")
        /\ alice  = _TETrace[i].alice
        /\ alice' = _TETrace[j].alice
        /\ a  = _TETrace[i].a
        /\ a' = _TETrace[j].a
        /\ b  = _TETrace[i].b
        /\ b' = _TETrace[j].b
        /\ bob  = _TETrace[i].bob
        /\ bob' = _TETrace[j].bob
        /\ pc  = _TETrace[i].pc
        /\ pc' = _TETrace[j].pc

\* Uncomment the ASSUME below to write the states of the error trace
\* to the given file in Json format. Note that you can pass any tuple
\* to `JsonSerialize`. For example, a sub-sequence of _TETrace.
    \* ASSUME
    \*     LET J == INSTANCE Json
    \*         IN J!JsonSerialize("Transfers_TTrace_1797718196.json", _TETrace)

=============================================================================

 Note that you can extract this module `Transfers_TEExpression`
  to a dedicated file to reuse `expression` (the module in the 
  dedicated `Transfers_TEExpression.tla` file takes precedence 
  over the module `Transfers_TEExpression` below).

---- MODULE Transfers_TEExpression ----
EXTENDS Sequences, TLCExt, Toolbox, Transfers, Naturals, TLC

expression == 
    [
        \* To hide variables of the `Transfers` spec from the error trace,
        \* remove the variables below.  The trace will be written in the order
        \* of the fields of this record.
        alice |-> alice
        ,a |-> a
        ,b |-> b
        ,bob |-> bob
        ,pc |-> pc
        
        \* Put additional constant-, state-, and action-level expressions here:
        \* ,_stateNumber |-> _TEPosition
        \* ,_aliceUnchanged |-> alice = alice'
        
        \* Format the `alice` variable as Json value.
        \* ,_aliceJson |->
        \*     LET J == INSTANCE Json
        \*     IN J!ToJson(alice)
        
        \* Lastly, you may build expressions over arbitrary sets of states by
        \* leveraging the _TETrace operator.  For example, this is how to
        \* count the number of times a spec variable changed up to the current
        \* state in the trace.
        \* ,_aliceModCount |->
        \*     LET F[s \in DOMAIN _TETrace] ==
        \*         IF s = 1 THEN 0
        \*         ELSE IF _TETrace[s].alice # _TETrace[s-1].alice
        \*             THEN 1 + F[s-1] ELSE F[s-1]
        \*     IN F[_TEPosition - 1]
    ]

=============================================================================



Parsing and semantic processing can take forever if the trace below is long.
 In this case, it is advised to uncomment the module below to deserialize the
 trace from a generated binary file.

\*
\*---- MODULE Transfers_TETrace ----
\*EXTENDS IOUtils, Transfers, TLC
\*
\*trace == IODeserialize("Transfers_TTrace_1797718196.bin", TRUE)
\*
\*=============================================================================
\*

---- MODULE Transfers_TETrace ----
EXTENDS Transfers, TLC

trace == 
    <<
    ([a |-> <<0, 0>>,b |-> <<0, 0>>,pc |-> <<"start", "start">>,bob |-> 50,alice |-> 50]),
    ([a |-> <<50, 0>>,b |-> <<0, 0>>,pc |-> <<"read_bob", "start">>,bob |-> 50,alice |-> 50]),
    ([a |-> <<50, 0>>,b |-> <<50, 0>>,pc |-> <<"write", "start">>,bob |-> 50,alice |-> 50]),
    ([a |-> <<50, 50>>,b |-> <<50, 0>>,pc |-> <<"write", "read_bob">>,bob |-> 50,alice |-> 50]),
    ([a |-> <<50, 50>>,b |-> <<50, 0>>,pc |-> <<"done", "read_bob">>,bob |-> 60,alice |-> 40]),
    ([a |-> <<50, 50>>,b |-> <<50, 60>>,pc |-> <<"done", "write">>,bob |-> 60,alice |-> 40]),
    ([a |-> <<50, 50>>,b |-> <<50, 60>>,pc |-> <<"done", "done">>,bob |-> 70,alice |-> 40])
    >>
----


=============================================================================

---- CONFIG Transfers_TTrace_1797718196 ----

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
\* Generated on Sat Dec 19 22:09:56 UTC 2026