-------------------- MODULE place_send --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

P == 1..2

VARIABLES l, x, c
vars == <<l, x, c>>

TypeOK ==
    /\ Len(l) <= 1 /\ l \in Seq(P)
    /\ x \in [P -> 0..1]
    /\ \A c_1 \in P: Len(c[c_1]) <= 1 /\ c[c_1] \in Seq([type: {"Ping"}] \cup [type: {"D"}, n: 0..1])

Init ==
    /\ l = <<>>
    /\ x = [self \in P |-> 0]
    /\ c = [self \in P |-> <<>>]

actA ==
    /\ (Len(l) > 0 => Len(c[l[1]]) < 1)
    /\ l' = (IF Len(l) > 0 THEN <<>> ELSE l)
    /\ c' = (IF Len(l) > 0 THEN [c EXCEPT ![l[1]] = Append(c[l[1]], [type |-> "D", n |-> 1])] ELSE c)
    /\ UNCHANGED x

B ==
    /\ l = <<>>
    /\ \E p \in P:
         /\ l' = <<p>>
         /\ UNCHANGED <<x, c>>

On_D(self) ==
    /\ c[self] # <<>>
    /\ LET msg == Head(c[self])
       IN  /\ msg.type = "D"
           /\ x' = [x EXCEPT ![self] = msg.n]
           /\ c' = [c EXCEPT ![self] = Tail(c[self])]
           /\ UNCHANGED l

Next ==
    \/ actA
    \/ B
    \/ \E self \in P: On_D(self)

Spec == Init /\ [][Next]_vars
==========================================================

---- place_send.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
