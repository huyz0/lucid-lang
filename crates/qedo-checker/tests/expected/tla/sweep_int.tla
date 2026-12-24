-------------------- MODULE sweep_int --------------------
\* Sweep and int
\* Written by `qedo export --tla`.
\* With N = 1.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in Int

Init ==
    /\ x = 0

Up ==
    /\ x < 5 + 1
    /\ IF (x + 1) \in -8..8
       THEN /\ x' = x + 1
       ELSE UNCHANGED vars

Next ==
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == x = 5 + 1
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* reaches the top
\* Possible if TLC finds this violated.
reaches_the_top == TypeOK => ~(x = 5 + 1)
=========================================================

---- sweep_int.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- sweep_int_reaches_the_top.cfg: reaches the top
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT reaches_the_top
-------------------- MODULE sweep_int --------------------
\* Sweep and int
\* Written by `qedo export --tla`.
\* With N = 2.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in Int

Init ==
    /\ x = 0

Up ==
    /\ x < 5 + 2
    /\ IF (x + 1) \in -8..8
       THEN /\ x' = x + 1
       ELSE UNCHANGED vars

Next ==
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == x = 5 + 2
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* reaches the top
\* Possible if TLC finds this violated.
reaches_the_top == TypeOK => ~(x = 5 + 2)
=========================================================

---- sweep_int.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- sweep_int_reaches_the_top.cfg: reaches the top
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT reaches_the_top
