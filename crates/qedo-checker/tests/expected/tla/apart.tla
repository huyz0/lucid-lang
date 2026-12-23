-------------------- MODULE apart --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES jobs, last_2, sum
vars == <<jobs, last_2, sum>>

TypeOK ==
    /\ Len(jobs) <= 2 /\ jobs \in Seq((0..2) \X (0..2))
    /\ last_2 \in ((0..2) \X (0..2)) \cup {none}
    /\ sum \in 0..8

Init ==
    /\ jobs = <<<<1, 2>>>>
    /\ last_2 = none
    /\ sum = 0

Add ==
    /\ Len(jobs) < 2
    /\ jobs' = Append(jobs, <<0, 1>>)
    /\ UNCHANGED <<last_2, sum>>

Take ==
    /\ Len(jobs) > 0
    /\ LET pair == Head(jobs)
       IN  /\ jobs' = Tail(jobs)
           /\ last_2' = <<pair[2], pair[1]>>
           /\ sum' = pair[1] + pair[2]

Total ==
    /\ (1 <= Len(jobs) => Assert((0 + (jobs[1][1] + jobs[1][2])) \in 0..8, "sum would leave its type"))
    /\ sum' = (IF 2 <= Len(jobs) THEN (IF 1 <= Len(jobs) THEN 0 + (jobs[1][1] + jobs[1][2]) ELSE 0) + (jobs[2][1] + jobs[2][2]) ELSE IF 1 <= Len(jobs) THEN 0 + (jobs[1][1] + jobs[1][2]) ELSE 0)
    /\ UNCHANGED <<jobs, last_2>>

Last ==
    /\ last_2 # none
    /\ LET pair == last_2
       IN  /\ sum' = pair[1]
           /\ UNCHANGED <<jobs, last_2>>

Next ==
    \/ Add
    \/ Take
    \/ Total
    \/ Last

Spec == Init /\ [][Next]_vars

\* six
six == ~(sum = 6)
=====================================================

---- apart.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT six
