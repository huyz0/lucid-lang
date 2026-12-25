-------------------- MODULE fixed_loops --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES sum, w, l
vars == <<sum, w, l>>

TypeOK ==
    /\ sum \in 0..40
    /\ w \in 0..2
    /\ Len(l) <= 3 /\ l \in Seq(0..3)

Init ==
    /\ sum = 0
    /\ w = 0
    /\ l = <<>>

Numbers ==
    /\ Assert((0 + 2) \in 0..40, "sum would leave its type")
    /\ Assert(((0 + 2) + 4) \in 0..40, "sum would leave its type")
    /\ sum' = ((0 + 2) + 4) + 6
    /\ UNCHANGED <<w, l>>

Keys ==
    /\ Assert((0 + 1) \in 0..40, "sum would leave its type")
    /\ sum' = (0 + 1) + 4
    /\ UNCHANGED <<w, l>>

Pairs ==
    /\ Assert((0 + (<<1, 1>>[1] * <<1, 1>>[2])) \in 0..40, "sum would leave its type")
    /\ Assert(((0 + (<<1, 1>>[1] * <<1, 1>>[2])) + (<<1, 2>>[1] * <<1, 2>>[2])) \in 0..40, "sum would leave its type")
    /\ sum' = ((0 + (<<1, 1>>[1] * <<1, 1>>[2])) + (<<1, 2>>[1] * <<1, 2>>[2])) + (<<2, 2>>[1] * <<2, 2>>[2])
    /\ UNCHANGED <<w, l>>

From ==
    /\ LET all == [i \in 1..(3 - w) |-> w + i - 1]
       IN  /\ (1 <= Len(all) => Assert((0 + (all[1] + 1)) \in 0..40, "sum would leave its type"))
           /\ LET new_sum == (IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + (all[1] + 1) ELSE 0) + (all[2] + 1) ELSE IF 1 <= Len(all) THEN 0 + (all[1] + 1) ELSE 0) + (all[3] + 1)
              IN  /\ (2 <= Len(all) => Assert(((IF 1 <= Len(all) THEN 0 + (all[1] + 1) ELSE 0) + (all[2] + 1)) \in 0..40, "sum would leave its type"))
                  /\ sum' = (IF 3 <= Len(all) THEN new_sum ELSE IF 2 <= Len(all) THEN (IF 1 <= Len(all) THEN 0 + (all[1] + 1) ELSE 0) + (all[2] + 1) ELSE IF 1 <= Len(all) THEN 0 + (all[1] + 1) ELSE 0)
                  /\ w' = (w + 1) % 3
                  /\ UNCHANGED l

Rest ==
    /\ l' = [i \in 1..(3 - w) |-> w + i - 1]
    /\ UNCHANGED <<sum, w>>

Next ==
    \/ Numbers
    \/ Keys
    \/ Pairs
    \/ From
    \/ Rest

Spec == Init /\ [][Next]_vars

\* keys
\* Possible if TLC finds this violated.
keys == TypeOK => ~(sum = 5)

\* pairs
\* Possible if TLC finds this violated.
pairs == TypeOK => ~(sum = 7)

\* numbers
\* Possible if TLC finds this violated.
numbers == TypeOK => ~(sum = 12)

\* from
\* Possible if TLC finds this violated.
from == TypeOK => ~(sum = 6)

\* rest
rest == \A i \in Elems(l): i <= 2
===========================================================

---- fixed_loops.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT rest

---- fixed_loops_keys.cfg: keys
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT keys

---- fixed_loops_pairs.cfg: pairs
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT pairs

---- fixed_loops_numbers.cfg: numbers
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT numbers

---- fixed_loops_from.cfg: from
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT from
