-------------------- MODULE names_of_copies --------------------
\* Names of copies in messages
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
B == {"red", "blue"}

VARIABLES pc, got, who, saw, c, d, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8
vars == <<pc, got, who, saw, c, d, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8>>

TypeOK ==
    /\ got \in 0..3
    /\ who \in B
    /\ saw \in 0..3
    /\ Len(c) <= 3 /\ c \in Seq([type: {"Bee"}, b: B] \cup [type: {"Maybe"}, b: B \cup {none}] \cup [type: {"Nam"}, b: {"red", "blue"}])
    /\ Len(d) <= 1 /\ d \in Seq(B)

Init ==
    /\ pc = "start"
    /\ got = 0
    /\ who = "red"
    /\ saw = 0
    /\ c = <<>>
    /\ d = <<>>
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}
    /\ matched_4 = {}
    /\ matched_5 = {}
    /\ matched_6 = {}
    /\ matched_7 = {}
    /\ matched_8 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Bee" /\ e.msg.b = "red" THEN {1} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Bee" /\ e.msg.b = "blue" THEN {1} ELSE {})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"d"} /\ e.msg = "blue" THEN {1} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"d"} /\ e.msg = "red" THEN {1} ELSE {})
    /\ matched_5' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "R" /\ e.id = 1 /\ e.channel \in {"d"} /\ e.msg = "blue" THEN {1} ELSE {})
    /\ matched_6' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "R" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Maybe" /\ e.msg.b # none /\ e.msg.b = "blue" THEN {1} ELSE {})
    /\ matched_7' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "R" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Maybe" /\ e.msg.b # none /\ e.msg.b = "red" THEN {1} ELSE {})
    /\ matched_8' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Bee" /\ e.msg.b = "red2" THEN {1} ELSE {})

S_start ==
    /\ pc = "start"
    /\ Len(c) < 3
    /\ Len(Append(c, [type |-> "Bee", b |-> "red"])) < 3
    /\ LET new_c == Append(Append(Append(c, [type |-> "Bee", b |-> "red"]), [type |-> "Maybe", b |-> "blue"]), [type |-> "Maybe", b |-> none])
       IN  /\ Len(Append(Append(c, [type |-> "Bee", b |-> "red"]), [type |-> "Maybe", b |-> "blue"])) < 3
           /\ Len(d) < 1
           /\ pc' = "Done"
           /\ c' = new_c
           /\ d' = Append(d, "blue")
           /\ UNCHANGED <<got, who, saw>>
           /\ Record(<<[kind |-> "step", actor |-> "S", id |-> 1, name |-> "start"], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> [type |-> "Bee", b |-> "red"]], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> [type |-> "Maybe", b |-> "blue"]], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> [type |-> "Maybe", b |-> none]], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "d", msg |-> "blue"]>>, FALSE)

S_process ==
    \/ S_start

On_Bee ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Bee"
           /\ msg.b = "red"
           /\ got' = got + 1
           /\ c' = Tail(c)
           /\ UNCHANGED <<pc, who, saw, d>>
           /\ Record(<<[kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

On_Maybe ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Maybe"
           /\ msg.b # none
           /\ msg.b = "blue"
           /\ got' = got + 1
           /\ c' = Tail(c)
           /\ UNCHANGED <<pc, who, saw, d>>
           /\ Record(<<[kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

R_On_Maybe ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Maybe"
           /\ msg.b = none
           /\ got' = got + 1
           /\ c' = Tail(c)
           /\ UNCHANGED <<pc, who, saw, d>>
           /\ Record(<<[kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

On_blue ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ msg = "blue"
           /\ who' = "blue"
           /\ d' = Tail(d)
           /\ UNCHANGED <<pc, got, saw, c>>
           /\ Record(<<[kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "d", msg |-> msg]>>, FALSE)

Look ==
    /\ saw = 0
    /\ saw' = (IF who = "red" THEN 1 ELSE IF who = "blue" THEN 2 ELSE saw)
    /\ UNCHANGED <<pc, got, who, c, d>>
    /\ Record(<<[kind |-> "step", actor |-> "R", id |-> 1, name |-> "Look"]>>, FALSE)

Next ==
    \/ S_process
    \/ On_Bee
    \/ On_Maybe
    \/ R_On_Maybe
    \/ On_blue
    \/ Look

Spec == Init /\ [][Next]_vars

\* sent
\* Possible if TLC finds this violated.
sent == TypeOK => ~(got = 3)

\* saw 1
\* Possible if TLC finds this violated.
saw_1 == TypeOK => ~(saw = 1)

\* saw 2
\* Possible if TLC finds this violated.
saw_2 == TypeOK => ~(saw = 2)

\* a
a == 1 \notin matched

\* b
b_2 == 1 \notin matched_2

\* c
c_2 == 1 \notin matched_3

\* d
d_2 == 1 \notin matched_4

\* e
e_2 == 1 \notin matched_5

\* f
f == 1 \notin matched_6

\* g
g == 1 \notin matched_7

\* h
h == 1 \notin matched_8
===============================================================

---- names_of_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT a
INVARIANT b_2
INVARIANT c_2
INVARIANT d_2
INVARIANT e_2
INVARIANT f
INVARIANT g
INVARIANT h

---- names_of_copies_sent.cfg: sent
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT sent

---- names_of_copies_saw_1.cfg: saw 1
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT saw_1

---- names_of_copies_saw_2.cfg: saw 2
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT saw_2
