-------------------- MODULE mixed_c26 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
RECURSIVE Closure(_)
Closure(set) ==
    CHOOSE C \in {
        IF p[2] \subseteq p[1] THEN p[1] ELSE Closure(p[1] \cup p[2]):
            p \in {
                <<R, {<<q[1][1], q[2][2]>>: q \in {q \in R \X R: q[1][2] = q[2][1]}}>>:
                    R \in {set}}}: TRUE

VARIABLES e, n
vars == <<e, n>>

RECURSIVE path(_, _, _)
RECURSIVE even(_)
RECURSIVE fact(_)
path(a, b, k) == a = b \/ (k > 0 /\ (\E c \in {"red", "green", "blue"}: <<a, c>> \in e /\ path(c, b, k - 1)))
odd(k) == IF k = 0 THEN FALSE ELSE even(k - 1)
even(k) == IF k = 0 THEN TRUE ELSE odd(k - 1)
fact(k) == IF k <= 0 THEN 1 ELSE k * fact(k - 1)

TypeOK ==
    /\ e \in SUBSET ({"red", "green", "blue"} \X {"red", "green", "blue"})
    /\ n \in 0..4

Init ==
    /\ e = {}
    /\ n = 0

A ==
    /\ \E a \in {"red", "green", "blue"}:
         /\ \E b \in {"red", "green", "blue"}:
              /\ (a # b /\ ~path(b, a, 3)) = TRUE
              /\ e' = e \cup {<<a, b>>}
              /\ n' = (IF even(n) /\ path("red", "blue", 3) THEN 4 ELSE fact(Min({n, 2})) + 1)

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* acyc
acyc == \A a, b \in {"red", "green", "blue"}: a # b => ~(path(a, b, 3) /\ path(b, a, 3))

\* reach
reach == \A a, b \in {"red", "green", "blue"}: a # b => path(a, b, 3) = (<<a, b>> \in Closure(e))

\* p
\* Possible if TLC finds this violated.
p == TypeOK => ~(n = 4)

\* r
\* Possible if TLC finds this violated.
r == TypeOK => ~(Cardinality(Closure(e)) = 3 /\ Cardinality(e) = 2)
=========================================================

---- mixed_c26.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT acyc
INVARIANT reach

---- mixed_c26_p.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p

---- mixed_c26_r.cfg: r
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT r
