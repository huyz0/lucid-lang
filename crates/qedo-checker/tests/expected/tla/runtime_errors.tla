-------------------- MODULE runtime_errors --------------------
\* Runtime errors
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q

VARIABLES n, l, d
vars == <<n, l, d>>

TypeOK ==
    /\ n \in 0..3
    /\ Len(l) <= 2 /\ l \in Seq(0..3)
    /\ d \in 0..3

Init ==
    /\ n = 0
    /\ l = <<>>
    /\ d = 0

Grow ==
    /\ n' = n + 1
    /\ UNCHANGED <<l, d>>

Push ==
    /\ l' = Append(l, 1)
    /\ UNCHANGED <<n, d>>

Divide ==
    /\ n = 2
    /\ d' = Quot(4, n - 2)
    /\ UNCHANGED <<n, l>>

Next ==
    \/ Grow
    \/ Push
    \/ Divide

Spec == Init /\ [][Next]_vars

\* n small
n_small == n <= 3
==============================================================

---- runtime_errors.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT n_small
