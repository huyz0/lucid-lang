-------------------- MODULE duplicate_fifo --------------------
\* Duplicate keeps order
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES sent, got, d
vars == <<sent, got, d>>

TypeOK ==
    /\ sent \in 0..2
    /\ Len(got) <= 3 /\ got \in Seq(0..1)
    /\ Len(d) <= 3 /\ d \in Seq([type: {"Data"}, n: 0..1])

Init ==
    /\ sent = 0
    /\ got = <<>>
    /\ d = <<>>

Send ==
    /\ sent < 2
    /\ Assert([type |-> "Data", n |-> 1 - sent] \in [type: {"Data"}, n: 0..1], "a message would leave its type")
    /\ Len(d) < 3
    /\ sent' = sent + 1
    /\ d' = Append(d, [type |-> "Data", n |-> 1 - sent])
    /\ UNCHANGED got

On_Data ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ msg.type = "Data"
           /\ Len(got) < 3
           /\ got' = Append(got, msg.n)
           /\ d' = Tail(d)
           /\ UNCHANGED sent

Duplicate ==
    /\ Len(d) < 3
    /\ \E i \in DOMAIN d:
         /\ \A j \in 1..(i - 1): d[j] # d[i]
         /\ d' = SubSeq(d, 1, i) \o SubSeq(d, i, Len(d))
         /\ UNCHANGED <<sent, got>>

Next ==
    \/ Send
    \/ On_Data
    \/ Duplicate

Spec == Init /\ [][Next]_vars

\* first in, first out
first_in_first_out == got = <<>> \/ Head(got) = 1

\* a copy arrives
\* Possible if TLC finds this violated.
a_copy_arrives == TypeOK => ~(got = <<1, 1, 0>>)
==============================================================

---- duplicate_fifo.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT first_in_first_out

---- duplicate_fifo_a_copy_arrives.cfg: a copy arrives
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_copy_arrives
