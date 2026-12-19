---- MODULE Hanoi_TTrace_1797718198 ----
EXTENDS Sequences, TLCExt, Toolbox, Naturals, TLC, Hanoi

_expression ==
    LET Hanoi_TEExpression == INSTANCE Hanoi_TEExpression
    IN Hanoi_TEExpression!expression
----

_trace ==
    LET Hanoi_TETrace == INSTANCE Hanoi_TETrace
    IN Hanoi_TETrace!trace
----

_inv ==
    ~(
        TLCGet("level") = Len(_TETrace)
        /\
        pegs = ([a |-> <<>>, b |-> <<>>, c |-> <<3, 2, 1>>])
    )
----

_init ==
    /\ pegs = _TETrace[1].pegs
----

_next ==
    /\ \E i,j \in DOMAIN _TETrace:
        /\ \/ /\ j = i + 1
              /\ i = TLCGet("level")
        /\ pegs  = _TETrace[i].pegs
        /\ pegs' = _TETrace[j].pegs

\* Uncomment the ASSUME below to write the states of the error trace
\* to the given file in Json format. Note that you can pass any tuple
\* to `JsonSerialize`. For example, a sub-sequence of _TETrace.
    \* ASSUME
    \*     LET J == INSTANCE Json
    \*         IN J!JsonSerialize("Hanoi_TTrace_1797718198.json", _TETrace)

=============================================================================

 Note that you can extract this module `Hanoi_TEExpression`
  to a dedicated file to reuse `expression` (the module in the 
  dedicated `Hanoi_TEExpression.tla` file takes precedence 
  over the module `Hanoi_TEExpression` below).

---- MODULE Hanoi_TEExpression ----
EXTENDS Sequences, TLCExt, Toolbox, Naturals, TLC, Hanoi

expression == 
    [
        \* To hide variables of the `Hanoi` spec from the error trace,
        \* remove the variables below.  The trace will be written in the order
        \* of the fields of this record.
        pegs |-> pegs
        
        \* Put additional constant-, state-, and action-level expressions here:
        \* ,_stateNumber |-> _TEPosition
        \* ,_pegsUnchanged |-> pegs = pegs'
        
        \* Format the `pegs` variable as Json value.
        \* ,_pegsJson |->
        \*     LET J == INSTANCE Json
        \*     IN J!ToJson(pegs)
        
        \* Lastly, you may build expressions over arbitrary sets of states by
        \* leveraging the _TETrace operator.  For example, this is how to
        \* count the number of times a spec variable changed up to the current
        \* state in the trace.
        \* ,_pegsModCount |->
        \*     LET F[s \in DOMAIN _TETrace] ==
        \*         IF s = 1 THEN 0
        \*         ELSE IF _TETrace[s].pegs # _TETrace[s-1].pegs
        \*             THEN 1 + F[s-1] ELSE F[s-1]
        \*     IN F[_TEPosition - 1]
    ]

=============================================================================



Parsing and semantic processing can take forever if the trace below is long.
 In this case, it is advised to uncomment the module below to deserialize the
 trace from a generated binary file.

\*
\*---- MODULE Hanoi_TETrace ----
\*EXTENDS IOUtils, TLC, Hanoi
\*
\*trace == IODeserialize("Hanoi_TTrace_1797718198.bin", TRUE)
\*
\*=============================================================================
\*

---- MODULE Hanoi_TETrace ----
EXTENDS TLC, Hanoi

trace == 
    <<
    ([pegs |-> [a |-> <<3, 2, 1>>, b |-> <<>>, c |-> <<>>]]),
    ([pegs |-> [a |-> <<3, 2>>, b |-> <<>>, c |-> <<1>>]]),
    ([pegs |-> [a |-> <<3>>, b |-> <<2>>, c |-> <<1>>]]),
    ([pegs |-> [a |-> <<3>>, b |-> <<2, 1>>, c |-> <<>>]]),
    ([pegs |-> [a |-> <<>>, b |-> <<2, 1>>, c |-> <<3>>]]),
    ([pegs |-> [a |-> <<1>>, b |-> <<2>>, c |-> <<3>>]]),
    ([pegs |-> [a |-> <<1>>, b |-> <<>>, c |-> <<3, 2>>]]),
    ([pegs |-> [a |-> <<>>, b |-> <<>>, c |-> <<3, 2, 1>>]])
    >>
----


=============================================================================

---- CONFIG Hanoi_TTrace_1797718198 ----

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
\* Generated on Sat Dec 19 22:09:59 UTC 2026