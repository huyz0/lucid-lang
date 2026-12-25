-------------------- MODULE mixed_c25 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
A == 1..2

VARIABLES g, v
vars == <<g, v>>

RECURSIVE fact(_)
mine(self) == v[self] + self
twice(n) == (n + n) + g
pick2(s) == IF s # {} THEN Min(s) ELSE 0
fact(n) == IF n <= 0 THEN 1 ELSE n * fact(n - 1)

TypeOK ==
    /\ g \in 0..6
    /\ v \in [A -> 0..6]

Init ==
    /\ g = 0
    /\ v = [self \in A |-> 0]

S(self) ==
    /\ mine(self) < 6
    /\ LET new_g == ((((v[self] + 1) + self) + twice(1)) + Sum([a \in A |-> IF a # self THEN [v EXCEPT ![self] = v[self] + 1][a] ELSE 0])) % 7
       IN  /\ Assert((v[self] + 1) \in 0..6, "v would leave its type")
           /\ g' = new_g
           /\ v' = [v EXCEPT ![self] = Max({v[self] + 1, pick2({x \in 0..6: x > (v[self] + 1) + self}) % 5})]

R(self) ==
    /\ g' = fact(Min({v[self], 3})) % 7
    /\ v' = [v EXCEPT ![self] = 0]

Next ==
    \/ \E self \in A: S(self)
    \/ \E self \in A: R(self)

Spec == Init /\ [][Next]_vars

\* a
a_2 == g # 5

\* b
b == \A a \in A: v[a] <= 5

\* c
c == twice(1) >= 2

\* d
d == g = fact(2) => pick2({g}) = 2
=========================================================

---- mixed_c25.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a_2
INVARIANT b
INVARIANT c
INVARIANT d
