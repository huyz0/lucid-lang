-------------------- MODULE prisoners --------------------
\* Prisoners
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Prisoner == 1..4

VARIABLES light_on, tally, visited, announced, switched
vars == <<light_on, tally, visited, announced, switched>>

counter == 1

TypeOK ==
    /\ light_on \in BOOLEAN
    /\ tally \in 0..8
    /\ visited \in SUBSET Prisoner
    /\ announced \in BOOLEAN
    /\ switched \in [Prisoner -> 0..2]

Init ==
    /\ light_on = FALSE
    /\ tally = 0
    /\ visited = {}
    /\ announced = FALSE
    /\ switched = [self \in Prisoner |-> 0]

Visit(self) ==
    /\ ~announced
    /\ light_on' = (IF self = counter THEN IF light_on THEN FALSE ELSE light_on ELSE IF ~light_on /\ switched[self] < 2 THEN TRUE ELSE light_on)
    /\ tally' = (IF self = counter THEN IF light_on THEN tally + 1 ELSE tally ELSE tally)
    /\ visited' = visited \cup {self}
    /\ announced' = (IF self = counter THEN IF light_on THEN IF tally + 1 = (2 * 4) - 3 THEN TRUE ELSE announced ELSE announced ELSE announced)
    /\ switched' = [switched EXCEPT ![self] = IF self = counter THEN switched[self] ELSE IF ~light_on /\ switched[self] < 2 THEN switched[self] + 1 ELSE switched[self]]

Next ==
    \/ \E self \in Prisoner: Visit(self)

\* The run may stop here, so this is no deadlock.
Ended == announced
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in Prisoner: WF_vars(Visit(self) /\ ~ENABLED (Visit(self) /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* no false announcement
no_false_announcement == announced => visited = Prisoner

\* eventually announced
eventually_announced == <>announced
=========================================================

---- prisoners.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT no_false_announcement
PROPERTY eventually_announced
