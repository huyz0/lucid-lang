-------------------- MODULE enabled_names --------------------
\* Names in a message
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES log, turns, parts, last_2, got, c, asks
vars == <<log, turns, parts, last_2, got, c, asks>>

TypeOK ==
    /\ Len(log) <= 2 /\ log \in Seq(0..1)
    /\ turns \in 0..3
    /\ parts \in [{"ana", "ben"} -> 0..1]
    /\ last_2 \in 0..3
    /\ got \in 0..1
    /\ Len(c) <= 1 /\ c \in Seq({"ana", "ben"})
    /\ Len(asks) <= 1 /\ asks \in Seq([type: {"Of"}, who: {"ana", "ben"}] \cup [type: {"Stop"}] \cup [type: {"cat"}])

Init ==
    /\ log = <<>>
    /\ turns = 0
    /\ parts = [x \in {"ana", "ben"} |-> 0]
    /\ last_2 = 0
    /\ got = 0
    /\ c = <<>>
    /\ asks = <<>>

Go ==
    /\ Len(c) < 1
    /\ c' = Append(c, "ben")
    /\ UNCHANGED <<log, turns, parts, last_2, got, asks>>

Tell ==
    /\ Len(asks) < 1
    /\ asks' = Append(asks, [type |-> "Of", who |-> "ben"])
    /\ UNCHANGED <<log, turns, parts, last_2, got, c>>

Log ==
    /\ log' = Append(log, 1)
    /\ turns' = turns + 1
    /\ parts' = [parts EXCEPT !["ana"] = 1]
    /\ last_2' = 2
    /\ UNCHANGED <<got, c, asks>>

On__ ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ got' = 1
           /\ c' = Tail(c)
           /\ UNCHANGED <<log, turns, parts, last_2, asks>>

S_On__ ==
    /\ asks # <<>>
    /\ LET msg == Head(asks)
       IN  /\ got' = 0
           /\ asks' = Tail(asks)
           /\ UNCHANGED <<log, turns, parts, last_2, c>>

Next ==
    \/ Go
    \/ Tell
    \/ Log
    \/ On__
    \/ S_On__

Spec == Init /\ [][Next]_vars

View == <<got, c, asks>>

\* Left out: "a parameter": `enabled` is not supported yet.

\* Left out: "a name": `enabled` is not supported yet.

\* Left out: "a value": `enabled` is not supported yet.

\* Left out: "a variant": `enabled` is not supported yet.

\* Left out: "another name": `enabled` is not supported yet.

\* Left out: "a full log": `enabled` is not supported yet.
=============================================================

---- enabled_names.cfg
SPECIFICATION Spec
CONSTANT none = none
VIEW View
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- left out: a parameter: `enabled` is not supported yet

---- left out: a name: `enabled` is not supported yet

---- left out: a value: `enabled` is not supported yet

---- left out: a variant: `enabled` is not supported yet

---- left out: another name: `enabled` is not supported yet

---- left out: a full log: `enabled` is not supported yet
