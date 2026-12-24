-------------------- MODULE long_sum_if --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a, c, x
vars == <<a, c, x>>

TypeOK ==
    /\ a \in 0..3
    /\ c \in BOOLEAN
    /\ x \in 0..3

Init ==
    /\ a = 1
    /\ c = TRUE
    /\ x = 0

A ==
    /\ LET new_x == IF ((IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + 1) % 4 ELSE ((x + a) + 2) % 4) + a > 2 /\ (IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + 1) % 4 ELSE ((x + a) + 2) % 4) # 3) \/ ((IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + 1) % 4 ELSE ((x + a) + 2) % 4) = 0 /\ a = 1) THEN ((((IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + 1) % 4 ELSE ((x + a) + 2) % 4) + a) + 1) + 1) % 4 ELSE (((IF (x + a > 2 /\ x # 3) \/ (x = 0 /\ a = 1) THEN (((x + a) + 0) + 1) % 4 ELSE ((x + a) + 2) % 4) + a) + 2) % 4
           new_x_1 == IF (new_x + a > 2 /\ new_x # 3) \/ (new_x = 0 /\ a = 1) THEN (((new_x + a) + 2) + 1) % 4 ELSE ((new_x + a) + 2) % 4
           new_x_2 == IF (new_x_1 + a > 2 /\ new_x_1 # 3) \/ (new_x_1 = 0 /\ a = 1) THEN (((new_x_1 + a) + 3) + 1) % 4 ELSE ((new_x_1 + a) + 2) % 4
       IN  /\ \E new_x_3 \in {IF c THEN IF (new_x_2 + a > 2 /\ new_x_2 # 3) \/ (new_x_2 = 0 /\ a = 1) THEN (((new_x_2 + a) + 4) + 1) % 4 ELSE ((new_x_2 + a) + 2) % 4 ELSE none}:
                /\ LET new_x_4 == IF (new_x_3 + a > 2 /\ new_x_3 # 3) \/ (new_x_3 = 0 /\ a = 1) THEN (((new_x_3 + a) + 5) + 1) % 4 ELSE ((new_x_3 + a) + 2) % 4
                       new_x_5 == IF (new_x_4 + a > 2 /\ new_x_4 # 3) \/ (new_x_4 = 0 /\ a = 1) THEN (((new_x_4 + a) + 6) + 1) % 4 ELSE ((new_x_4 + a) + 2) % 4
                   IN  /\ \E new_x_6 \in {IF c THEN IF (new_x_5 + a > 2 /\ new_x_5 # 3) \/ (new_x_5 = 0 /\ a = 1) THEN (((new_x_5 + a) + 7) + 1) % 4 ELSE ((new_x_5 + a) + 2) % 4 ELSE none}:
                            /\ LET new_x_7 == IF (new_x_6 + a > 2 /\ new_x_6 # 3) \/ (new_x_6 = 0 /\ a = 1) THEN (((new_x_6 + a) + 8) + 1) % 4 ELSE ((new_x_6 + a) + 2) % 4
                                   new_x_8 == IF (new_x_7 + a > 2 /\ new_x_7 # 3) \/ (new_x_7 = 0 /\ a = 1) THEN (((new_x_7 + a) + 9) + 1) % 4 ELSE ((new_x_7 + a) + 2) % 4
                               IN  /\ \E new_x_9 \in {IF c THEN IF (new_x_8 + a > 2 /\ new_x_8 # 3) \/ (new_x_8 = 0 /\ a = 1) THEN (((new_x_8 + a) + 10) + 1) % 4 ELSE ((new_x_8 + a) + 2) % 4 ELSE none}:
                                        /\ LET new_x_10 == IF (new_x_9 + a > 2 /\ new_x_9 # 3) \/ (new_x_9 = 0 /\ a = 1) THEN (((new_x_9 + a) + 11) + 1) % 4 ELSE ((new_x_9 + a) + 2) % 4
                                               new_x_11 == IF (new_x_10 + a > 2 /\ new_x_10 # 3) \/ (new_x_10 = 0 /\ a = 1) THEN (((new_x_10 + a) + 12) + 1) % 4 ELSE ((new_x_10 + a) + 2) % 4
                                           IN  /\ \E new_x_12 \in {IF c THEN IF (new_x_11 + a > 2 /\ new_x_11 # 3) \/ (new_x_11 = 0 /\ a = 1) THEN (((new_x_11 + a) + 13) + 1) % 4 ELSE ((new_x_11 + a) + 2) % 4 ELSE none}:
                                                    /\ LET new_x_13 == IF (new_x_12 + a > 2 /\ new_x_12 # 3) \/ (new_x_12 = 0 /\ a = 1) THEN (((new_x_12 + a) + 14) + 1) % 4 ELSE ((new_x_12 + a) + 2) % 4
                                                           new_x_14 == IF (new_x_13 + a > 2 /\ new_x_13 # 3) \/ (new_x_13 = 0 /\ a = 1) THEN (((new_x_13 + a) + 15) + 1) % 4 ELSE ((new_x_13 + a) + 2) % 4
                                                       IN  /\ \E new_x_15 \in {IF c THEN IF (new_x_14 + a > 2 /\ new_x_14 # 3) \/ (new_x_14 = 0 /\ a = 1) THEN (((new_x_14 + a) + 16) + 1) % 4 ELSE ((new_x_14 + a) + 2) % 4 ELSE none}:
                                                                /\ LET new_x_16 == IF (new_x_15 + a > 2 /\ new_x_15 # 3) \/ (new_x_15 = 0 /\ a = 1) THEN (((new_x_15 + a) + 17) + 1) % 4 ELSE ((new_x_15 + a) + 2) % 4
                                                                       new_x_17 == IF (new_x_16 + a > 2 /\ new_x_16 # 3) \/ (new_x_16 = 0 /\ a = 1) THEN (((new_x_16 + a) + 18) + 1) % 4 ELSE ((new_x_16 + a) + 2) % 4
                                                                   IN  /\ \E new_x_18 \in {IF c THEN IF (new_x_17 + a > 2 /\ new_x_17 # 3) \/ (new_x_17 = 0 /\ a = 1) THEN (((new_x_17 + a) + 19) + 1) % 4 ELSE ((new_x_17 + a) + 2) % 4 ELSE none}:
                                                                            /\ LET new_x_19 == IF (new_x_18 + a > 2 /\ new_x_18 # 3) \/ (new_x_18 = 0 /\ a = 1) THEN (((new_x_18 + a) + 20) + 1) % 4 ELSE ((new_x_18 + a) + 2) % 4
                                                                                   new_x_20 == IF (new_x_19 + a > 2 /\ new_x_19 # 3) \/ (new_x_19 = 0 /\ a = 1) THEN (((new_x_19 + a) + 21) + 1) % 4 ELSE ((new_x_19 + a) + 2) % 4
                                                                               IN  /\ \E new_x_21 \in {IF c THEN IF (new_x_20 + a > 2 /\ new_x_20 # 3) \/ (new_x_20 = 0 /\ a = 1) THEN (((new_x_20 + a) + 22) + 1) % 4 ELSE ((new_x_20 + a) + 2) % 4 ELSE none}:
                                                                                        /\ LET new_x_22 == IF (new_x_21 + a > 2 /\ new_x_21 # 3) \/ (new_x_21 = 0 /\ a = 1) THEN (((new_x_21 + a) + 23) + 1) % 4 ELSE ((new_x_21 + a) + 2) % 4
                                                                                           IN  /\ a' = (a + 1) % 4
                                                                                               /\ x' = (IF c THEN new_x_22 ELSE x)
                                                                                               /\ UNCHANGED c

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
===========================================================

---- long_sum_if.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
