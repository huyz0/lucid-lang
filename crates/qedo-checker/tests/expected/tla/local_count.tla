-------------------- MODULE local_count --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES row, y
vars == <<row, y>>

TypeOK ==
    /\ Len(row) <= 3 /\ row \in Seq(0..2)
    /\ y \in 0..9

Init ==
    /\ row = <<0, 1>>
    /\ y = 0

A ==
    /\ LET new_y == Cardinality({<<i, i_1>> \in (DOMAIN SelectSeq(row, LAMBDA a: a > 0)) \X (DOMAIN SelectSeq(row, LAMBDA a: a > 0)): LET a_1 == SelectSeq(row, LAMBDA a: a > 0)[i] b == SelectSeq(row, LAMBDA a: a > 0)[i_1] IN a_1 = b})
       IN  /\ y' = new_y
           /\ UNCHANGED row

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
===========================================================

---- local_count.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
