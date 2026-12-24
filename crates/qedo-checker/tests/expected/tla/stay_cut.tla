-------------------- MODULE stay_cut --------------------
\* A search that was cut
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES asked
vars == <<asked>>

TypeOK ==
    /\ asked \in 0..5

Init ==
    /\ asked = 0

Ask ==
    /\ asked < 5
    /\ asked' = asked + 1

Next ==
    \/ Ask

\* The run may stop here, so this is no deadlock.
Ended == asked = 5
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Ask /\ ~ENABLED (Ask /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* every request comes
every_request_comes == <>(asked = 5)
========================================================

---- stay_cut.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY every_request_comes
