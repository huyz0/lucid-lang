-------------------- MODULE recursive_maps --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

NameOrder == <<"a", "b">>
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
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

VARIABLES m, n
vars == <<m, n>>

RECURSIVE push(_, _)
RECURSIVE level(_)
RECURSIVE reached(_)
RECURSIVE mark(_, _)
RECURSIVE squares(_, _)
push(q, k) == IF k = 0 THEN q ELSE push([x \in {"a", "b"} |-> Append(q[x], k)], k - 1)
level(k) == IF k = 0 \/ Cardinality(DOMAIN level(k - 1)) = 9 THEN <<>> ELSE [x \in reached(k) |-> k]
reached(k) == IF k = 0 THEN {0} ELSE {y \in 0..2: y \in DOMAIN level(k - 1)} \cup {k}
cost(k) == IF k = 1 THEN [x \in {"a", "b"} |-> 1] ELSE <<>>
mark(q, k) == IF k = 0 THEN Cardinality(DOMAIN q) ELSE mark([x \in (DOMAIN q) \cup {k} |-> 1], k - 1)
mark_3(q, k) == IF k = 0 THEN Cardinality(DOMAIN q) ELSE mark([x \in (DOMAIN q) \cup {k} |-> 1], k - 1)
mark_4(q, k) == IF k = 0 THEN Cardinality(DOMAIN q) ELSE mark([x \in (DOMAIN q) \cup {k} |-> 1], k - 1)
squares(q, k) == IF k = 0 THEN q ELSE squares([x \in (DOMAIN q) \cup {k} |-> IF x = k THEN k * k ELSE q[x]], k - 1)
squares_3(q, k) == IF k = 0 THEN q ELSE squares([x \in (DOMAIN q) \cup {k} |-> IF x = k THEN k * k ELSE q[x]], k - 1)
twice(k) == squares(<<>>, k) = squares(<<>>, k) /\ squares_3((0 :> 0), k)[0] = 0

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

\* mark
mark_2 == mark((0 :> 1), n) = n + 1

\* mark one
mark_one == mark_3((0 :> 1), 1) = 2 /\ mark_4((2 :> 0) @@ (1 :> 0), 1) = 2

\* squares
squares_2 == Sum([i_1 \in DOMAIN (LET ks == Sorted(DOMAIN squares(<<>>, n), LAMBDA a, b: a < b) IN [i \in DOMAIN ks |-> squares(<<>>, n)[ks[i]]]) |-> LET v == (LET ks == Sorted(DOMAIN squares(<<>>, n), LAMBDA a, b: a < b) IN [i \in DOMAIN ks |-> squares(<<>>, n)[ks[i]]])[i_1] IN v]) = <<0, 1, 5>>[n + 1]

\* twice
twice_2 == twice(n)
==============================================================

---- recursive_maps.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT r
INVARIANT l
INVARIANT c
INVARIANT mark_2
INVARIANT mark_one
INVARIANT squares_2
INVARIANT twice_2

---- recursive_maps_p.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p
