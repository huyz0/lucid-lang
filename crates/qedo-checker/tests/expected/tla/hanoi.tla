-------------------- MODULE hanoi --------------------
\* Tower of Hanoi
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES pegs
vars == <<pegs>>

top(p) == pegs[p][Len(pegs[p])]

TypeOK ==
    /\ DOMAIN pegs = {"a", "b", "c"} /\ (\A k \in DOMAIN pegs: Len(pegs[k]) <= 3 /\ pegs[k] \in Seq(1..3))

Init ==
    /\ pegs = ("c" :> <<>>) @@ ("b" :> <<>>) @@ ("a" :> <<3, 2, 1>>)

Move ==
    /\ \E from_peg \in {"a", "b", "c"}:
         /\ \E to_peg \in {"a", "b", "c"}:
              /\ from_peg # to_peg
              /\ Len(pegs[from_peg]) > 0
              /\ (Len(pegs[to_peg]) = 0 \/ top(to_peg) > top(from_peg)) = TRUE
              /\ LET disk == top(from_peg)
                     new_pegs == LET s == [i \in 1..(Len(pegs[from_peg]) - 1) |-> i - 1] IN [i \in DOMAIN s |-> LET i_1 == s[i] IN pegs[from_peg][i_1 + 1]]
                 IN  /\ pegs' = [pegs EXCEPT ![from_peg] = new_pegs, ![to_peg] = Append([pegs EXCEPT ![from_peg] = new_pegs][to_peg], disk)]

Next ==
    \/ Move

Spec == Init /\ [][Next]_vars

\* solvable
\* Possible if TLC finds this violated.
solvable == TypeOK => ~(pegs["c"] = <<3, 2, 1>>)

\* disks stay sorted
disks_stay_sorted == \A p \in {"a", "b", "c"}: \A i \in Elems([i \in 1..(Len(pegs[p]) - 1) |-> 1 + i - 1]): pegs[p][(i - 1) + 1] > pegs[p][i + 1]
=====================================================

---- hanoi.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT disks_stay_sorted

---- hanoi_solvable.cfg: solvable
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT solvable
