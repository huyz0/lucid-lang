-------------------- MODULE place_optional --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES o, l
vars == <<o, l>>

TypeOK ==
    /\ o = none \/ (o.a \in 0..1 /\ (Len(o.l) <= 2 /\ o.l \in Seq(0..1)))
    /\ Len(l) <= 1 /\ (\A i \in DOMAIN l: l[i].a \in 0..1 /\ (Len(l[i].l) <= 2 /\ l[i].l \in Seq(0..1)))

Init ==
    /\ o = none
    /\ l = <<>>

actA ==
    /\ o' = (IF o # none THEN [o EXCEPT !.a = 1] ELSE o)
    /\ UNCHANGED l

actA2 ==
    /\ ((o # none /\ o.l # <<>>) => Assert(1 \in DOMAIN o.l, "o has no such place"))
    /\ ((o # none /\ o.l # <<>>) => Assert(1 \in DOMAIN [o EXCEPT !.l[1] = 0].l, "o has no such place"))
    /\ o' = (IF o # none /\ o.l # <<>> THEN [o EXCEPT !.l[1] = 1 - [o EXCEPT !.l[1] = 0].l[1]] ELSE o)
    /\ UNCHANGED l

actC ==
    /\ LET new_l == IF Len([l EXCEPT ![1].a = 1 - l[1].a][1].l) < 2 THEN Append([l EXCEPT ![1].a = 1 - l[1].a][1].l, 1) ELSE <<>>
       IN  /\ (Len(l) > 0 => Assert(1 \in DOMAIN l, "l has no such place"))
           /\ (Len(l) > 0 => Assert(1 \in DOMAIN [l EXCEPT ![1].a = 1 - l[1].a], "l has no such place"))
           /\ l' = (IF Len(l) > 0 THEN [l EXCEPT ![1].a = 1 - l[1].a, ![1].l = new_l] ELSE <<[a |-> 0, l |-> <<1>>]>>)
           /\ UNCHANGED o

actB ==
    /\ o' = [a |-> 0, l |-> <<1>>]
    /\ UNCHANGED l

Next ==
    \/ actA
    \/ actA2
    \/ actC
    \/ actB

Spec == Init /\ [][Next]_vars
==============================================================

---- place_optional.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
