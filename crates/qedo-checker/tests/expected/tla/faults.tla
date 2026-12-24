-------------------- MODULE faults --------------------
\* Faults
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Server == 1..2

VARIABLES count, disk, crashed
vars == <<count, disk, crashed>>

TypeOK ==
    /\ count \in [Server -> 0..2]
    /\ disk \in [Server -> 0..2]
    /\ crashed \in [Server -> BOOLEAN]

Init ==
    /\ count = [self \in Server |-> 0]
    /\ disk = [self \in Server |-> 0]
    /\ crashed = [self \in Server |-> FALSE]

Work(self) ==
    /\ ~crashed[self]
    /\ count[self] < 2
    /\ count' = [count EXCEPT ![self] = count[self] + 1]
    /\ disk' = [disk EXCEPT ![self] = count[self] + 1]
    /\ UNCHANGED crashed

Crash(self) ==
    /\ ~crashed[self]
    /\ crashed' = [crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<count, disk>>

Restart(self) ==
    /\ crashed[self]
    /\ count' = [count EXCEPT ![self] = 0]
    /\ crashed' = [crashed EXCEPT ![self] = FALSE]
    /\ UNCHANGED disk

Next ==
    \/ \E self \in Server: Work(self)
    \/ \E self \in Server: Crash(self)
    \/ \E self \in Server: Restart(self)

\* A run may stop where none of these is possible.
FairStep ==
    FALSE

Fairness ==
    TRUE

Spec == Init /\ [][Next]_vars /\ Fairness

\* disk survives a restart
\* Possible if TLC finds this violated.
disk_survives_a_restart == TypeOK => ~(\E s \in Server: disk[s] = 2 /\ count[s] = 0)

\* work keeps happening
work_keeps_happening == [](<>((\A s \in Server: count[s] = 2) = TRUE))
======================================================

---- faults.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY work_keeps_happening

---- faults_disk_survives_a_restart.cfg: disk survives a restart
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT disk_survives_a_restart
