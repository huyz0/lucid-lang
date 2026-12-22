-------------------- MODULE branch_maps --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES m, n
vars == <<m, n>>

off(c) == IF c THEN <<>> ELSE [k \in {k \in {"a", "b"}: m[k] = 0} |-> 1]
on_(c) == IF c THEN [k \in {k \in {"a", "b"}: m[k] = 1} |-> 1] ELSE <<>>
maybe(c) == IF c THEN <<>> ELSE IF n = 0 THEN none ELSE m

TypeOK ==
    /\ m \in [{"a", "b"} -> 0..1]
    /\ n \in 0..2

Init ==
    /\ m = [x \in {"a", "b"} |-> 0]
    /\ n = 0

F ==
    /\ \E k \in {"a", "b"}:
         /\ LET new_n == Cardinality(DOMAIN (LET c == [m EXCEPT ![k] = 1 - m[k]]["a"] = 1 IN IF c THEN [k_1 \in {k_1 \in {"a", "b"}: [m EXCEPT ![k] = 1 - m[k]][k_1] = 1} |-> 1] ELSE <<>>))
            IN  /\ m' = [m EXCEPT ![k] = 1 - m[k]]
                /\ n' = new_n

G ==
    /\ n' = Cardinality(DOMAIN off(n > 0))
    /\ UNCHANGED m

Next ==
    \/ F
    \/ G

Spec == Init /\ [][Next]_vars

\* a
a == n <= 2

\* empty
empty == on_(FALSE) = <<>> /\ Cardinality(DOMAIN off(TRUE)) = 0

\* maybe
maybe_2 == (n > 0 \/ maybe(FALSE) = none) /\ maybe(TRUE) = <<>>

\* keys
keys == ("a" \in DOMAIN on_(TRUE)) = (m["a"] = 1)
===========================================================

---- branch_maps.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
INVARIANT empty
INVARIANT maybe_2
INVARIANT keys
