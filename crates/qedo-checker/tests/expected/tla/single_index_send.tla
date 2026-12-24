-------------------- MODULE single_index_send --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

One == {1}

VARIABLES k, y, q
vars == <<k, y, q>>

TypeOK ==
    /\ k \in 0..2
    /\ y \in 0..1
    /\ Len(q) <= 1 /\ q \in Seq(0..1)

Init ==
    /\ k = 1
    /\ y = 0
    /\ q = <<>>

Pick ==
    /\ \E v \in 0..2:
         /\ k' = v
         /\ UNCHANGED <<y, q>>

Send ==
    /\ Assert((IF k \in One THEN k ELSE Assert(FALSE, "there is no such copy of One")) # none, "there is no copy here")
    /\ Len(q) < 1
    /\ q' = Append(q, 1)
    /\ UNCHANGED <<k, y>>

On_message ==
    /\ q # <<>>
    /\ LET msg == Head(q)
       IN  /\ msg = 1
           /\ y' = 1
           /\ q' = Tail(q)
           /\ UNCHANGED k

Next ==
    \/ Pick
    \/ Send
    \/ On_message

Spec == Init /\ [][Next]_vars

\* x
x == y < 2
=================================================================

---- single_index_send.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT x
