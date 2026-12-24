-------------------- MODULE mixed_c18 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, l
vars == <<x, l>>

TypeOK ==
    /\ x \in 0..3
    /\ Len(l) <= 2 /\ l \in Seq(0..3)

Init ==
    /\ x = 0
    /\ l = <<>>

A ==
    /\ x' = (x + 1) % 4
    /\ UNCHANGED l

B ==
    /\ (x = 2 /\ (l = <<>> \/ Head(Tail(l)) = 1)) = TRUE
    /\ l' = Append(l, 1)
    /\ UNCHANGED x

C ==
    /\ x = 3
    /\ ((x = 3 \/ l[5] = 1) => Assert(Len(l) < 2, "no \\ \"quote\" 'x'"))
    /\ x' = 0
    /\ UNCHANGED l

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars
=========================================================

---- mixed_c18.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
