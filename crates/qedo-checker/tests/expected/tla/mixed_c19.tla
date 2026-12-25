-------------------- MODULE mixed_c19 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q

VARIABLES a, c, y, x
vars == <<a, c, y, x>>

TypeOK ==
    /\ a \in 0..3
    /\ c \in BOOLEAN
    /\ y \in 0..1
    /\ x \in 0..3

Init ==
    /\ a = 1
    /\ c = TRUE
    /\ y = 0
    /\ x = 0

B ==
    /\ y' = 1 - y
    /\ UNCHANGED <<a, c, x>>

A ==
    /\ LET new_x == IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN ((x + a) + Quot(0, y)) % 4 ELSE ((x + a) + 2) % 4
       IN  /\ \E new_x_1 \in {IF c /\ y = 1 THEN IF (new_x + a > 2 /\ new_x # 3) \/ (new_x = 0 /\ a = 1) THEN ((new_x + a) + Quot(1, y)) % 4 ELSE ((new_x + a) + 2) % 4 ELSE none}:
                /\ LET new_x_2 == IF (new_x_1 + a > 2 /\ new_x_1 # 3) \/ (new_x_1 = 0 /\ a = 1) THEN ((new_x_1 + a) + Quot(2, y)) % 4 ELSE ((new_x_1 + a) + 2) % 4
                   IN  /\ \E new_x_3 \in {IF c /\ y = 1 THEN IF (new_x_2 + a > 2 /\ new_x_2 # 3) \/ (new_x_2 = 0 /\ a = 1) THEN ((new_x_2 + a) + Quot(3, y)) % 4 ELSE ((new_x_2 + a) + 2) % 4 ELSE none}:
                            /\ LET new_x_4 == IF (new_x_3 + a > 2 /\ new_x_3 # 3) \/ (new_x_3 = 0 /\ a = 1) THEN ((new_x_3 + a) + Quot(4, y)) % 4 ELSE ((new_x_3 + a) + 2) % 4
                               IN  /\ \E new_x_5 \in {IF c /\ y = 1 THEN IF (new_x_4 + a > 2 /\ new_x_4 # 3) \/ (new_x_4 = 0 /\ a = 1) THEN ((new_x_4 + a) + Quot(5, y)) % 4 ELSE ((new_x_4 + a) + 2) % 4 ELSE none}:
                                        /\ LET new_x_6 == IF (new_x_5 + a > 2 /\ new_x_5 # 3) \/ (new_x_5 = 0 /\ a = 1) THEN ((new_x_5 + a) + Quot(6, y)) % 4 ELSE ((new_x_5 + a) + 2) % 4
                                           IN  /\ \E new_x_7 \in {IF c /\ y = 1 THEN IF (new_x_6 + a > 2 /\ new_x_6 # 3) \/ (new_x_6 = 0 /\ a = 1) THEN ((new_x_6 + a) + Quot(7, y)) % 4 ELSE ((new_x_6 + a) + 2) % 4 ELSE none}:
                                                    /\ LET new_x_8 == IF (new_x_7 + a > 2 /\ new_x_7 # 3) \/ (new_x_7 = 0 /\ a = 1) THEN ((new_x_7 + a) + Quot(8, y)) % 4 ELSE ((new_x_7 + a) + 2) % 4
                                                       IN  /\ \E new_x_9 \in {IF c /\ y = 1 THEN IF (new_x_8 + a > 2 /\ new_x_8 # 3) \/ (new_x_8 = 0 /\ a = 1) THEN ((new_x_8 + a) + Quot(9, y)) % 4 ELSE ((new_x_8 + a) + 2) % 4 ELSE none}:
                                                                /\ (c => y = 1)
                                                                /\ x' = (IF c THEN new_x_9 ELSE 0)
                                                                /\ UNCHANGED <<a, c, y>>

Next ==
    \/ B
    \/ A

Spec == Init /\ [][Next]_vars
=========================================================

---- mixed_c19.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
