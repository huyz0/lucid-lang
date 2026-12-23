-------------------- MODULE none_has_no_length --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES pair
vars == <<pair>>

TypeOK ==
    /\ pair \in ((0..2) \X (0..2)) \cup {none}

Init ==
    /\ pair = <<1, 2>>

Drop ==
    /\ pair' = none

Next ==
    \/ Drop

Spec == Init /\ [][Next]_vars

\* two
two == Len(pair) = 2
==================================================================

---- none_has_no_length.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT two
