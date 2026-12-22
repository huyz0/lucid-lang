-------------------- MODULE recursive_maps --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES m, n
vars == <<m, n>>

RECURSIVE push(_, _)
push(q, k) == IF k = 0 THEN q ELSE push([x \in {"a", "b"} |-> Append(q[x], k)], k - 1)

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

\* p
\* Possible if TLC finds this violated.
p == TypeOK => ~(m["a"] = <<2, 1>>)
==============================================================

---- recursive_maps.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- recursive_maps_p.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p
