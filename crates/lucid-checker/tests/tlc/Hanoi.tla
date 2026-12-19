---- MODULE Hanoi ----
\* Mirror of crates/lucid-core/tests/scenarios/hanoi.lucid.
EXTENDS Naturals, Sequences
VARIABLES pegs
Pegs == {"a", "b", "c"}
Init == pegs = [p \in Pegs |-> IF p = "a" THEN <<3, 2, 1>> ELSE <<>>]
Top(p) == pegs[p][Len(pegs[p])]
Move(from, to) ==
    /\ from /= to
    /\ Len(pegs[from]) > 0
    /\ IF Len(pegs[to]) = 0 THEN TRUE ELSE Top(to) > Top(from)
    /\ pegs' = [pegs EXCEPT ![from] = SubSeq(@, 1, Len(@) - 1), ![to] = Append(@, Top(from))]
Next == \E f, t \in Pegs : Move(f, t)
Sorted == \A p \in Pegs : \A i \in 2..Len(pegs[p]) : pegs[p][i - 1] > pegs[p][i]
NotSolved == pegs["c"] /= <<3, 2, 1>>
====
