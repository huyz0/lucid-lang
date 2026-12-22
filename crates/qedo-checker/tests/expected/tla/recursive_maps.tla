-------------------- MODULE recursive_maps --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

NameOrder == <<"a", "b">>
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of S as a sequence.
Sorted(S, Less(_, _)) ==
    [i \in 1..Cardinality(S) |->
        CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE LET x == CHOOSE x \in S: TRUE IN f[x] + SumOver(f, S \ {x})
Sum(f) == SumOver(f, DOMAIN f)

VARIABLES m, n
vars == <<m, n>>

RECURSIVE push(_, _)
RECURSIVE level(_)
RECURSIVE reached(_)
push(q, k) == IF k = 0 THEN q ELSE push([x \in {"a", "b"} |-> Append(q[x], k)], k - 1)
level(k) == IF k = 0 \/ Cardinality(DOMAIN level(k - 1)) = 9 THEN <<>> ELSE [x \in reached(k) |-> k]
reached(k) == IF k = 0 THEN {0} ELSE {y \in 0..2: y \in DOMAIN level(k - 1)} \cup {k}
cost(k) == IF k = 1 THEN [x \in {"a", "b"} |-> 1] ELSE <<>>

TypeOK ==
    /\ DOMAIN m = {"a", "b"} /\ (\A k \in DOMAIN m: Len(m[k]) <= 2 /\ m[k] \in Seq(0..2))
    /\ n \in 0..2

Init ==
    /\ m = [x \in {"a", "b"} |-> <<>>]
    /\ n = 0

A ==
    /\ m' = push([k \in {"a", "b"} |-> <<>>], (n + 1) % 3)
    /\ n' = (n + 1) % 3

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* r
r == 2 \in reached(2)

\* l
l == Cardinality(DOMAIN level(n)) \in 0..3

\* c
c == Sum([i_1 \in DOMAIN (LET ks == Sorted(DOMAIN cost(n), LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> cost(n)[ks[i]]]) |-> LET v == (LET ks == Sorted(DOMAIN cost(n), LAMBDA a, b: Before(a, b)) IN [i \in DOMAIN ks |-> cost(n)[ks[i]]])[i_1] IN v]) = (IF n = 1 THEN 2 ELSE 0)

\* p
\* Possible if TLC finds this violated.
p == TypeOK => ~(m["a"] = <<2, 1>>)
==============================================================

---- recursive_maps.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT r
INVARIANT l
INVARIANT c

---- recursive_maps_p.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p
