-------------------- MODULE start_for_none --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES delay, tries, retry
vars == <<delay, tries, retry>>

TypeOK ==
    /\ delay \in (1..3) \cup {none}
    /\ tries \in 0..2
    /\ retry \in (0..3) \cup {none}

Init ==
    /\ delay = none
    /\ tries = 0
    /\ retry = none

Send ==
    /\ (tries < 2 /\ (retry = none \/ retry = 0)) = TRUE
    /\ Assert(delay # none, "a number is needed here")
    /\ tries' = tries + 1
    /\ retry' = delay
    /\ UNCHANGED delay

Hint ==
    /\ delay = none
    /\ delay' = 2
    /\ UNCHANGED <<tries, retry>>

Tick ==
    /\ (retry # none /\ retry > 0)
    /\ retry' = (IF (retry # none /\ retry > 0) THEN retry - 1 ELSE retry)
    /\ UNCHANGED <<delay, tries>>

Next ==
    \/ Send
    \/ Hint
    \/ Tick

\* A run may stop where none of these is possible.
FairStep ==
    \/ Send
    \/ Tick

Fairness ==
    /\ WF_vars(Send)
    /\ WF_vars(Tick)

Spec == Init /\ [][Next]_vars /\ Fairness

\* stops
stops == <>(tries = 2)

\* runs
\* Possible if TLC finds this violated.
runs == TypeOK => ~(retry = 2)
==============================================================

---- start_for_none.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY stops

---- start_for_none_runs.cfg: runs
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT runs
