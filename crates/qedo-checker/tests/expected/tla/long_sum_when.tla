-------------------- MODULE long_sum_when --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a, c, x, l
vars == <<a, c, x, l>>

TypeOK ==
    /\ a \in 0..3
    /\ c \in BOOLEAN
    /\ x \in 0..3
    /\ Len(l) <= 1 /\ l \in Seq(0..3)

Init ==
    /\ a = 1
    /\ c = TRUE
    /\ x = 0
    /\ l = <<>>

A ==
    /\ LET new_x == IF ((IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + l[1]) % 4 ELSE ((x + a) + 2) % 4) + a > 2 /\ (IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + l[1]) % 4 ELSE ((x + a) + 2) % 4) # 3) \/ ((IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + l[1]) % 4 ELSE ((x + a) + 2) % 4) = 0 /\ a = 1) THEN ((((IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + l[1]) % 4 ELSE ((x + a) + 2) % 4) + a) + 1) + l[1]) % 4 ELSE (((IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + l[1]) % 4 ELSE ((x + a) + 2) % 4) + a) + 2) % 4
           new_x_1 == IF (new_x + a > 2 /\ new_x # 3) \/ (new_x = 0 /\ a = 1) THEN (((new_x + a) + 2) + l[1]) % 4 ELSE ((new_x + a) + 2) % 4
           new_x_2 == IF (new_x_1 + a > 2 /\ new_x_1 # 3) \/ (new_x_1 = 0 /\ a = 1) THEN (((new_x_1 + a) + 3) + l[1]) % 4 ELSE ((new_x_1 + a) + 2) % 4
       IN  /\ \E new_x_3 \in {IF (c => l # <<>>) THEN IF c THEN IF a = 0 THEN (((((new_x_2 * new_x_2) + (new_x_2 * new_x_2)) + (a * 31)) + l[1]) + 1) % 4 ELSE IF a = 1 THEN (((((new_x_2 * new_x_2) + (new_x_2 * new_x_2)) + (a * 21)) + l[1]) + 2) % 4 ELSE (((((new_x_2 * new_x_2) + (new_x_2 * new_x_2)) + (a * 71)) + l[1]) + 1) % 4 ELSE ((((((x * x) + (a * 11)) + (Len(l) * 7)) + (x * 3)) + (a * a)) + 9) % 4 ELSE none}:
                /\ \E new_x_4 \in {IF (c => l # <<>>) THEN IF c THEN IF a = 0 THEN (((((new_x_2 * new_x_2) + (new_x_2 * new_x_2)) + (a * 31)) + l[1]) + 1) % 4 ELSE IF a = 1 THEN (((((new_x_2 * new_x_2) + (new_x_2 * new_x_2)) + (a * 21)) + l[1]) + 2) % 4 ELSE (((((new_x_2 * new_x_2) + (new_x_2 * new_x_2)) + (a * 71)) + l[1]) + 1) % 4 ELSE ((((((x * x) + (a * 11)) + (Len(l) * 7)) + (x * 3)) + (a * a)) + 9) % 4 ELSE none}:
                     /\ (c => l # <<>>)
                     /\ a' = (a + 1) % 4
                     /\ x' = new_x_4
                     /\ UNCHANGED <<c, l>>

B ==
    /\ c' = (~c)
    /\ l' = (IF l = <<>> THEN <<a>> ELSE <<>>)
    /\ UNCHANGED <<a, x>>

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars

\* x
\* Possible if TLC finds this violated.
x_2 == TypeOK => ~(x = 3 /\ c)
=============================================================

---- long_sum_when.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- long_sum_when_x_2.cfg: x
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT x_2
