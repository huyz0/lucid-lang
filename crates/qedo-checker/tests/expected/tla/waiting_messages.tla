-------------------- MODULE waiting_messages --------------------
\* Waiting for messages
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Desk == {"ana", "ben"}

VARIABLES got, Reader_pc, Ear_pc, Eye_pc, wide, empty, mail
vars == <<got, Reader_pc, Ear_pc, Eye_pc, wide, empty, mail>>

TypeOK ==
    /\ got \in [Desk -> BOOLEAN]
    /\ Len(wide) <= 1 /\ (\A i \in DOMAIN wide: (wide[i].type = "Hi" /\ (Len(wide[i].all) <= 40 /\ wide[i].all \in Seq(0..99))) \/ wide[i].type = "Bye")
    /\ Len(empty) <= 1 /\ (\A i \in DOMAIN empty: (empty[i].type = "Hi" /\ (Len(empty[i].all) <= 40 /\ empty[i].all \in Seq(0..99))) \/ empty[i].type = "Bye")
    /\ \A c \in Desk: Len(mail[c]) <= 1 /\ (\A i \in DOMAIN mail[c]: (mail[c][i].type = "Hi" /\ (Len(mail[c][i].all) <= 40 /\ mail[c][i].all \in Seq(0..99))) \/ mail[c][i].type = "Bye")

Init ==
    /\ got = [self \in Desk |-> FALSE]
    /\ Reader_pc = "start"
    /\ Ear_pc = "start"
    /\ Eye_pc = "start"
    /\ wide = <<>>
    /\ empty = <<>>
    /\ mail = [self \in Desk |-> <<>>]

Fill ==
    /\ LET new_wide == Append(wide, [type |-> "Hi", all |-> <<10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30>>])
       IN  /\ Len(wide) < 1
           /\ wide' = new_wide
           /\ UNCHANGED <<got, Reader_pc, Ear_pc, Eye_pc, empty, mail>>

Post ==
    /\ (\A q \in Desk: Len(mail[q]) < 1)
    /\ mail' = [q \in Desk |-> Append(mail[q], [type |-> "Bye"])]
    /\ UNCHANGED <<got, Reader_pc, Ear_pc, Eye_pc, wide, empty>>

On_Hi(self) ==
    /\ empty # <<>>
    /\ LET msg == Head(empty)
       IN  /\ msg.type = "Hi"
           /\ got' = [got EXCEPT ![self] = TRUE]
           /\ empty' = Tail(empty)
           /\ UNCHANGED <<Reader_pc, Ear_pc, Eye_pc, wide, mail>>

On_Bye(self) ==
    /\ empty # <<>>
    /\ LET msg == Head(empty)
       IN  /\ msg.type = "Bye"
           /\ got' = [got EXCEPT ![self] = TRUE]
           /\ empty' = Tail(empty)
           /\ UNCHANGED <<Reader_pc, Ear_pc, Eye_pc, wide, mail>>

Desk_On_Bye(self) ==
    /\ mail[self] # <<>>
    /\ LET msg == Head(mail[self])
       IN  /\ msg.type = "Bye"
           /\ ~got[self]
           /\ got' = [got EXCEPT ![self] = TRUE]
           /\ mail' = [mail EXCEPT ![self] = Tail(mail[self])]
           /\ UNCHANGED <<Reader_pc, Ear_pc, Eye_pc, wide, empty>>

Reader_start ==
    /\ Reader_pc = "start"
    /\ wide # <<>>
    /\ LET msg == Head(wide)
       IN  /\ msg.type = "Bye"
           /\ Reader_pc' = "Done"
           /\ wide' = Tail(wide)
           /\ UNCHANGED <<got, Ear_pc, Eye_pc, empty, mail>>

Reader_process ==
    \/ Reader_start

Ear_start ==
    /\ Ear_pc = "start"
    /\ got["ana"] /\ "ana" = "ben"
    /\ Ear_pc' = "Done"
    /\ UNCHANGED <<got, Reader_pc, Eye_pc, wide, empty, mail>>

Ear_process ==
    \/ Ear_start

Eye_start ==
    /\ Eye_pc = "start"
    /\ (Reader_pc = "Done" \/ (Ear_pc = "start" /\ Ear_pc = "Done")) = TRUE
    /\ Eye_pc' = "look"
    /\ UNCHANGED <<got, Reader_pc, Ear_pc, wide, empty, mail>>

Eye_look ==
    /\ Eye_pc = "look"
    /\ Eye_pc' = "Done"
    /\ UNCHANGED <<got, Reader_pc, Ear_pc, wide, empty, mail>>

Eye_process ==
    \/ Eye_start
    \/ Eye_look

Next ==
    \/ Fill
    \/ Post
    \/ \E self \in Desk: On_Hi(self)
    \/ \E self \in Desk: On_Bye(self)
    \/ \E self \in Desk: Desk_On_Bye(self)
    \/ Reader_process
    \/ Ear_process
    \/ Eye_process

\* The run may stop here, so this is no deadlock.
Ended == Reader_pc = "Done" /\ Ear_pc = "Done" /\ Eye_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
================================================================

---- waiting_messages.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
