-------------------- MODULE mixed_c11 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Abs(n) == IF n < 0 THEN -n ELSE n
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Cell == {<<0, 0>>, <<0, 1>>, <<1, 0>>}

VARIABLES v, seen
vars == <<v, seen>>

TypeOK ==
    /\ v \in [Cell -> 0..2]
    /\ seen \in [Cell -> SUBSET Cell]

Init ==
    /\ v = [self \in Cell |-> ((<<0, 0>> :> 2) @@ (<<0, 1>> :> 1) @@ (<<1, 0>> :> 0))[self]]
    /\ seen = [self \in Cell |-> {}]

Mv(self) ==
    /\ v[self] > 0
    /\ \E o \in {c \in Cell: Abs(c[1] - self[1]) + Abs(c[2] - self[2]) = 1}:
         /\ v[o] < 2
         /\ Assert((v[self] - 1) \in 0..2, "v would leave its type")
         /\ v' = [v EXCEPT ![self] = v[self] - 1, ![o] = [v EXCEPT ![self] = v[self] - 1][o] + 1]
         /\ seen' = [seen EXCEPT ![self] = seen[self] \cup {o}]

Next ==
    \/ \E self \in Cell: Mv(self)

Spec == Init /\ [][Next]_vars

\* a
a == Sum([c \in Cell |-> v[c]]) = 3

\* b
\* Possible if TLC finds this violated.
b == TypeOK => ~(v[<<1, 0>>] = 2)

\* d
d == \A c \in Cell: c = c
=========================================================

---- mixed_c11.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
INVARIANT d

---- mixed_c11_b.cfg: b
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT b
