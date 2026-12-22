-------------------- MODULE long_values --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y, m
vars == <<x, y, m>>

TypeOK ==
    /\ x \in 0..9
    /\ y \in 0..9
    /\ m \in [0..2 -> 0..9]

Init ==
    /\ x = 0
    /\ y = 0
    /\ m = [x_1 \in 0..2 |-> 0]

Whole ==
    /\ LET new_x == (((((((IF y > 1 THEN ((((((((y + 1) % 7) * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 9 ELSE ((((((((y + 1) % 7) * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 9) * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 8
       IN  /\ x' = (IF x = 0 THEN IF y > 2 THEN new_x ELSE IF y > 1 THEN ((((((((y + 1) % 7) * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 9 ELSE ((((((((y + 1) % 7) * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 9 ELSE 0)
           /\ y' = (IF x = 0 THEN y ELSE (y + 1) % 4)
           /\ UNCHANGED m

Place ==
    /\ LET new_m == ((((((x * 3) + (y * 5)) + ([m EXCEPT ![1] = IF y > 1 THEN ((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 3 ELSE ((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 3][0] * 2)) + ([m EXCEPT ![1] = IF y > 1 THEN ((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 3 ELSE ((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 3][1] * 3)) + [m EXCEPT ![1] = IF y > 1 THEN ((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 3 ELSE ((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 3][2]) + 1) % 2
           new_m_1 == (((((([m EXCEPT ![1] = IF y > 1 THEN ((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 3 ELSE ((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 3][1] * 3) + (y * 5)) + ([m EXCEPT ![1] = IF y > 1 THEN ((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 3 ELSE ((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 3][0] * 2)) + ([m EXCEPT ![1] = IF y > 1 THEN ((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 3 ELSE ((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 3][1] * 3)) + [m EXCEPT ![1] = IF y > 1 THEN ((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + 1) % 3 ELSE ((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + 2) % 3][2]) + 1) % 2
       IN  /\ m' = [m EXCEPT ![1] = IF x = 0 THEN IF y > 2 THEN new_m ELSE new_m_1 ELSE m[1], ![0] = [m EXCEPT ![1] = IF x = 0 THEN IF y > 2 THEN new_m ELSE new_m_1 ELSE m[1]][1]]
           /\ UNCHANGED <<x, y>>

Half ==
    /\ LET new_m == ((((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + ((x * y) * 2)) + ((m[1] * m[2]) * y)) + 1) % 3
           new_m_1 == ((((((x * 3) + (y * 5)) + ([m EXCEPT ![1] = new_m][0] * 2)) + ([m EXCEPT ![1] = new_m][1] * 3)) + [m EXCEPT ![1] = new_m][2]) + 1) % 2
           new_m_2 == ((((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + ((x * y) * 3)) + ((m[1] * m[2]) * x)) + 2) % 3
       IN  /\ (x = 0 => m[0] < 2)
           /\ m' = [m EXCEPT ![1] = IF x = 0 THEN IF y > 2 THEN new_m_1 ELSE new_m ELSE new_m_2]
           /\ UNCHANGED <<x, y>>

Other ==
    /\ LET new_m == ((((((((x * 3) + (y * 5)) + (m[0] * 2)) + (m[1] * 3)) + m[2]) + ((x * y) * 2)) + ((m[1] * m[2]) * y)) + 1) % 3
           new_m_1 == ((((((x * 3) + (y * 5)) + ([m EXCEPT ![1] = new_m][0] * 2)) + ([m EXCEPT ![1] = new_m][1] * 3)) + [m EXCEPT ![1] = new_m][2]) + 1) % 2
           new_m_2 == ((((((((x * 2) + (y * 3)) + (m[0] * 5)) + (m[1] * 2)) + m[2]) + ((x * y) * 3)) + ((m[1] * m[2]) * x)) + 2) % 3
       IN  /\ (~(x = 0) => m[0] < 2)
           /\ m' = [m EXCEPT ![1] = IF x = 0 THEN IF y > 2 THEN new_m_1 ELSE new_m ELSE new_m_2]
           /\ UNCHANGED <<x, y>>

Next ==
    \/ Whole
    \/ Place
    \/ Half
    \/ Other

Spec == Init /\ [][Next]_vars

\* x
\* Possible if TLC finds this violated.
x_2 == TypeOK => ~(x = 7)

\* m
m_2 == m[2] = 0
===========================================================

---- long_values.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT m_2

---- long_values_x_2.cfg: x
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT x_2
