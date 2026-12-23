-------------------- MODULE loop_neighbours --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a
vars == <<a>>

left(i) == IF i > 0 THEN i - 1 ELSE 3 - 1
right(i) == IF i < 3 - 1 THEN i + 1 ELSE 0

TypeOK ==
    /\ a \in [0..2 -> 0..1]

Init ==
    /\ a = [x \in 0..(3 - 1) |-> 0]

Flip ==
    /\ \E i \in 0..(3 - 1):
         /\ (-1 \in {left(i), right(i)} => Assert(-1 \in DOMAIN a, "a has no such place"))
         /\ LET new_a == 1 - [(IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a) EXCEPT ![0] = IF 0 \in {left(i), right(i)} THEN 1 - (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0] ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0]][1]
                new_a_1 == 1 - [(IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a) EXCEPT ![0] = IF 0 \in {left(i), right(i)} THEN 1 - (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0] ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0], ![1] = IF 1 \in {left(i), right(i)} THEN new_a ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[1]][2]
                new_a_2 == 1 - [(IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a) EXCEPT ![0] = IF 0 \in {left(i), right(i)} THEN 1 - (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0] ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0], ![1] = IF 1 \in {left(i), right(i)} THEN new_a ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[1], ![2] = IF 2 \in {left(i), right(i)} THEN new_a_1 ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[2]][3]
            IN  /\ \E new_a_3 \in {IF 3 \in {left(i), right(i)} THEN [(IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a) EXCEPT ![0] = IF 0 \in {left(i), right(i)} THEN 1 - (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0] ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0], ![1] = IF 1 \in {left(i), right(i)} THEN new_a ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[1], ![2] = IF 2 \in {left(i), right(i)} THEN new_a_1 ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[2], ![3] = new_a_2] ELSE [(IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a) EXCEPT ![0] = IF 0 \in {left(i), right(i)} THEN 1 - (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0] ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0], ![1] = IF 1 \in {left(i), right(i)} THEN new_a ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[1], ![2] = IF 2 \in {left(i), right(i)} THEN new_a_1 ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[2]]}:
                     /\ \E new_a_4 \in {IF 3 \in {left(i), right(i)} THEN [(IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a) EXCEPT ![0] = IF 0 \in {left(i), right(i)} THEN 1 - (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0] ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0], ![1] = IF 1 \in {left(i), right(i)} THEN new_a ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[1], ![2] = IF 2 \in {left(i), right(i)} THEN new_a_1 ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[2], ![3] = new_a_2] ELSE [(IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a) EXCEPT ![0] = IF 0 \in {left(i), right(i)} THEN 1 - (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0] ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0], ![1] = IF 1 \in {left(i), right(i)} THEN new_a ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[1], ![2] = IF 2 \in {left(i), right(i)} THEN new_a_1 ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[2]]}:
                          /\ (3 \in {left(i), right(i)} => Assert(3 \in DOMAIN [(IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a) EXCEPT ![0] = IF 0 \in {left(i), right(i)} THEN 1 - (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0] ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[0], ![1] = IF 1 \in {left(i), right(i)} THEN new_a ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[1], ![2] = IF 2 \in {left(i), right(i)} THEN new_a_1 ELSE (IF -1 \in {left(i), right(i)} THEN [a EXCEPT ![-1] = 1 - a[-1]] ELSE a)[2]], "a has no such place"))
                          /\ a' = new_a_4

Next ==
    \/ Flip

Spec == Init /\ [][Next]_vars

\* p
\* Possible if TLC finds this violated.
p == TypeOK => ~(a[0] = 1)
===============================================================

---- loop_neighbours.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- loop_neighbours_p.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p
