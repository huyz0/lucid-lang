-------------------- MODULE one_copy_each --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES sent, got, q, loose
vars == <<sent, got, q, loose>>

there(o) == o # none /\ o \in {0, 1}

TypeOK ==
    /\ sent \in 0..2
    /\ got \in (0..1) \cup {none}
    /\ Len(q) <= 2 /\ q \in Seq([type: {"Put"}, v: 0..1] \cup [type: {"Wipe"}])
    /\ Len(loose) <= 1 /\ loose \in Seq([type: {"Put"}, v: 0..1] \cup [type: {"Wipe"}])

Init ==
    /\ sent = 0
    /\ got = none
    /\ q = <<>>
    /\ loose = <<>>

Send ==
    /\ sent < 2
    /\ Len(q) < 2
    /\ sent' = sent + 1
    /\ q' = Append(q, [type |-> "Put", v |-> sent % 2])
    /\ loose' = (IF Len(loose) < 1 THEN Append(loose, [type |-> "Wipe"]) ELSE loose)
    /\ UNCHANGED got

On_Put ==
    /\ q # <<>>
    /\ LET msg == Head(q)
       IN  /\ msg.type = "Put"
           /\ got' = msg.v
           /\ q' = Tail(q)
           /\ UNCHANGED <<sent, loose>>

On_Wipe ==
    /\ q # <<>>
    /\ LET msg == Head(q)
       IN  /\ msg.type = "Wipe"
           /\ got' = 0
           /\ q' = Tail(q)
           /\ UNCHANGED <<sent, loose>>

Hub_On_Put ==
    /\ loose # <<>>
    /\ LET msg == Head(loose)
       IN  /\ msg.type = "Put"
           /\ got' = 1
           /\ loose' = Tail(loose)
           /\ UNCHANGED <<sent, q>>

Hub_On_Wipe ==
    /\ loose # <<>>
    /\ LET msg == Head(loose)
       IN  /\ msg.type = "Wipe"
           /\ got' = none
           /\ loose' = Tail(loose)
           /\ UNCHANGED <<sent, q>>

Next ==
    \/ Send
    \/ On_Put
    \/ On_Wipe
    \/ Hub_On_Put
    \/ Hub_On_Wipe

Spec == Init /\ [][Next]_vars

\* one
\* Possible if TLC finds this violated.
one == TypeOK => ~(got = 1)

\* there
there_2 == got = none \/ there(got)
=============================================================

---- one_copy_each.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT there_2

---- one_copy_each_one.cfg: one
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT one
