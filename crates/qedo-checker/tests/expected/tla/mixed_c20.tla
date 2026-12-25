-------------------- MODULE mixed_c20 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
T == 1..2

VARIABLES n, i, pc, loop, k
vars == <<n, i, pc, loop, k>>

TypeOK ==
    /\ n \in Int
    /\ i \in [T -> Int]

Init ==
    /\ n = 0
    /\ i = [self \in T |-> 0]
    /\ pc = [self \in T |-> "start"]
    /\ loop = [self \in T |-> none]
    /\ k = [self \in T |-> none]

T_start(self) ==
    /\ pc[self] = "start"
    /\ IF (i[self] + (3 * self)) \in -8..8
       THEN /\ i' = [i EXCEPT ![self] = i[self] + (3 * self)]
            /\ pc' = [pc EXCEPT ![self] = "a"]
            /\ loop' = [loop EXCEPT ![self] = <<1, 3>>]
            /\ k' = [k EXCEPT ![self] = 3]
            /\ UNCHANGED n
       ELSE UNCHANGED vars

T_a(self) ==
    /\ pc[self] = "a"
    /\ IF Max({n, i[self]}) \in -8..8
       THEN /\ IF loop[self] = <<>>
               THEN /\ n' = Max({n, i[self]})
                    /\ pc' = [pc EXCEPT ![self] = "b"]
                    /\ loop' = [loop EXCEPT ![self] = none]
                    /\ k' = [k EXCEPT ![self] = none]
                    /\ UNCHANGED i
               ELSE /\ IF (i[self] + (Head(loop[self]) * self)) \in -8..8
                       THEN /\ n' = Max({n, i[self]})
                            /\ i' = [i EXCEPT ![self] = i[self] + (Head(loop[self]) * self)]
                            /\ pc' = [pc EXCEPT ![self] = "a"]
                            /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
                            /\ k' = [k EXCEPT ![self] = Head(loop[self])]
                       ELSE UNCHANGED vars
       ELSE UNCHANGED vars

T_b(self) ==
    /\ pc[self] = "b"
    /\ n = 14
    /\ IF (i[self] - i[1]) \in -8..8
       THEN /\ n' = i[self] - i[1]
            /\ pc' = [pc EXCEPT ![self] = "Done"]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ k' = [k EXCEPT ![self] = none]
            /\ UNCHANGED i
       ELSE UNCHANGED vars

T_process(self) ==
    \/ T_start(self)
    \/ T_a(self)
    \/ T_b(self)

Next ==
    \/ \E self \in T: T_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in T: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in T: WF_vars(T_process(self) /\ ~ENABLED (T_process(self) /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* a
a == n = 0 \/ n \in {3, 4, 7, 6, 8, 14}

\* b
b == <>((\A t \in T: pc[t] = "Done") = TRUE)

\* c
\* Possible if TLC finds this violated.
c_2 == TypeOK => ~(n = 7)
=========================================================

---- mixed_c20.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
PROPERTY b

---- mixed_c20_c_2.cfg: c
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT c_2
