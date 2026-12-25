-------------------- MODULE mixed_c17 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE

VARIABLES s, y
vars == <<s, y>>

TypeOK ==
    /\ s \in SUBSET (0..2)
    /\ y \in 0..2

Init ==
    /\ s = {0, 1}
    /\ y = 0

A ==
    /\ \E a \in s:
         /\ LET new_s == {b \in s: b # a} \cup {a}
            IN  /\ s' = new_s
                /\ y' = a

B ==
    /\ y' = Sum([<<a_1, b>> \in ({a \in s: a > 0}) \X ({a \in s: a > 0}) |-> a_1])
    /\ UNCHANGED s

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars

\* x
x == \A a, b \in {a \in s: a > 0}: a <= b \/ b <= a
=========================================================

---- mixed_c17.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT x
