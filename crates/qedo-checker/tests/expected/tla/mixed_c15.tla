-------------------- MODULE mixed_c15 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* The members of a set as a sequence.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
A == {1, 3}

VARIABLES v
vars == <<v>>

TypeOK ==
    /\ v \in [A -> 0..9]

Init ==
    /\ v = [self \in A |-> 0]

G(self) ==
    /\ v[self] = 0
    /\ v' = [v EXCEPT ![self] = self]

Next ==
    \/ \E self \in A: G(self)

Spec == Init /\ [][Next]_vars

\* a
\* Possible if TLC finds this violated.
a == TypeOK => ~(v[3] = 3)

\* s
s == Sum([a_1 \in A |-> v[a_1]]) <= 4

\* f
f == v[Sorted(A, LAMBDA a_1, b: a_1 < b)[1]] <= 1
=========================================================

---- mixed_c15.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT s
INVARIANT f

---- mixed_c15_a.cfg: a
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a
