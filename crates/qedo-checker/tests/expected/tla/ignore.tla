-------------------- MODULE ignore --------------------
\* Ignore
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES pos, log, turns
vars == <<pos, log, turns>>

TypeOK ==
    /\ pos \in 0..3
    /\ Len(log) <= 6 /\ log \in Seq(0..3)
    /\ turns \in 0..3

Init ==
    /\ pos = 0
    /\ log = <<>>
    /\ turns = 0

Step ==
    /\ pos < 3
    /\ pos' = pos + 1
    /\ log' = (IF Len(log) < 6 THEN Append(log, pos + 1) ELSE log)
    /\ UNCHANGED turns

Back ==
    /\ pos > 0 /\ turns < 3
    /\ pos' = pos - 1
    /\ turns' = turns + 1
    /\ UNCHANGED log

Next ==
    \/ Step
    \/ Back

Spec == Init /\ [][Next]_vars

View == <<pos>>

\* in range
in_range == pos <= 3

\* back home
\* Possible if TLC finds this violated.
back_home == TypeOK => ~(pos = 0 /\ turns > 0)
======================================================

---- ignore.cfg
SPECIFICATION Spec
CONSTANT none = none
VIEW View
INVARIANT TypeOK
INVARIANT in_range

---- ignore_back_home.cfg: back home
SPECIFICATION Spec
CONSTANT none = none
VIEW View
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT back_home
