---- MODULE Missionaries_TTrace_1797718197 ----
EXTENDS Sequences, Missionaries, TLCExt, Toolbox, Naturals, TLC

_expression ==
    LET Missionaries_TEExpression == INSTANCE Missionaries_TEExpression
    IN Missionaries_TEExpression!expression
----

_trace ==
    LET Missionaries_TETrace == INSTANCE Missionaries_TETrace
    IN Missionaries_TETrace!trace
----

_inv ==
    ~(
        TLCGet("level") = Len(_TETrace)
        /\
        cannibals = ([east |-> 0, west |-> 3])
        /\
        missionaries = ([east |-> 0, west |-> 3])
        /\
        boat = ("west")
    )
----

_init ==
    /\ cannibals = _TETrace[1].cannibals
    /\ boat = _TETrace[1].boat
    /\ missionaries = _TETrace[1].missionaries
----

_next ==
    /\ \E i,j \in DOMAIN _TETrace:
        /\ \/ /\ j = i + 1
              /\ i = TLCGet("level")
        /\ cannibals  = _TETrace[i].cannibals
        /\ cannibals' = _TETrace[j].cannibals
        /\ boat  = _TETrace[i].boat
        /\ boat' = _TETrace[j].boat
        /\ missionaries  = _TETrace[i].missionaries
        /\ missionaries' = _TETrace[j].missionaries

\* Uncomment the ASSUME below to write the states of the error trace
\* to the given file in Json format. Note that you can pass any tuple
\* to `JsonSerialize`. For example, a sub-sequence of _TETrace.
    \* ASSUME
    \*     LET J == INSTANCE Json
    \*         IN J!JsonSerialize("Missionaries_TTrace_1797718197.json", _TETrace)

=============================================================================

 Note that you can extract this module `Missionaries_TEExpression`
  to a dedicated file to reuse `expression` (the module in the 
  dedicated `Missionaries_TEExpression.tla` file takes precedence 
  over the module `Missionaries_TEExpression` below).

---- MODULE Missionaries_TEExpression ----
EXTENDS Sequences, Missionaries, TLCExt, Toolbox, Naturals, TLC

expression == 
    [
        \* To hide variables of the `Missionaries` spec from the error trace,
        \* remove the variables below.  The trace will be written in the order
        \* of the fields of this record.
        cannibals |-> cannibals
        ,boat |-> boat
        ,missionaries |-> missionaries
        
        \* Put additional constant-, state-, and action-level expressions here:
        \* ,_stateNumber |-> _TEPosition
        \* ,_cannibalsUnchanged |-> cannibals = cannibals'
        
        \* Format the `cannibals` variable as Json value.
        \* ,_cannibalsJson |->
        \*     LET J == INSTANCE Json
        \*     IN J!ToJson(cannibals)
        
        \* Lastly, you may build expressions over arbitrary sets of states by
        \* leveraging the _TETrace operator.  For example, this is how to
        \* count the number of times a spec variable changed up to the current
        \* state in the trace.
        \* ,_cannibalsModCount |->
        \*     LET F[s \in DOMAIN _TETrace] ==
        \*         IF s = 1 THEN 0
        \*         ELSE IF _TETrace[s].cannibals # _TETrace[s-1].cannibals
        \*             THEN 1 + F[s-1] ELSE F[s-1]
        \*     IN F[_TEPosition - 1]
    ]

=============================================================================



Parsing and semantic processing can take forever if the trace below is long.
 In this case, it is advised to uncomment the module below to deserialize the
 trace from a generated binary file.

\*
\*---- MODULE Missionaries_TETrace ----
\*EXTENDS IOUtils, Missionaries, TLC
\*
\*trace == IODeserialize("Missionaries_TTrace_1797718197.bin", TRUE)
\*
\*=============================================================================
\*

---- MODULE Missionaries_TETrace ----
EXTENDS Missionaries, TLC

trace == 
    <<
    ([cannibals |-> [east |-> 3, west |-> 0],missionaries |-> [east |-> 3, west |-> 0],boat |-> "east"]),
    ([cannibals |-> [east |-> 2, west |-> 1],missionaries |-> [east |-> 2, west |-> 1],boat |-> "west"]),
    ([cannibals |-> [east |-> 2, west |-> 1],missionaries |-> [east |-> 3, west |-> 0],boat |-> "east"]),
    ([cannibals |-> [east |-> 0, west |-> 3],missionaries |-> [east |-> 3, west |-> 0],boat |-> "west"]),
    ([cannibals |-> [east |-> 1, west |-> 2],missionaries |-> [east |-> 3, west |-> 0],boat |-> "east"]),
    ([cannibals |-> [east |-> 1, west |-> 2],missionaries |-> [east |-> 1, west |-> 2],boat |-> "west"]),
    ([cannibals |-> [east |-> 2, west |-> 1],missionaries |-> [east |-> 2, west |-> 1],boat |-> "east"]),
    ([cannibals |-> [east |-> 2, west |-> 1],missionaries |-> [east |-> 0, west |-> 3],boat |-> "west"]),
    ([cannibals |-> [east |-> 3, west |-> 0],missionaries |-> [east |-> 0, west |-> 3],boat |-> "east"]),
    ([cannibals |-> [east |-> 1, west |-> 2],missionaries |-> [east |-> 0, west |-> 3],boat |-> "west"]),
    ([cannibals |-> [east |-> 1, west |-> 2],missionaries |-> [east |-> 1, west |-> 2],boat |-> "east"]),
    ([cannibals |-> [east |-> 0, west |-> 3],missionaries |-> [east |-> 0, west |-> 3],boat |-> "west"])
    >>
----


=============================================================================

---- CONFIG Missionaries_TTrace_1797718197 ----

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
\* Generated on Sat Dec 19 22:09:57 UTC 2026