-------------------- MODULE fields_of_copies --------------------
\* Copies whose elements have fields
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
D == {[type |-> "W"], [type |-> "V", k |-> 0], [type |-> "V", k |-> 1]}

VARIABLES got, last_2, pc, c, d, matched, matched_2, matched_3, matched_4
vars == <<got, last_2, pc, c, d, matched, matched_2, matched_3, matched_4>>

TypeOK ==
    /\ got \in 0..9
    /\ last_2 \in D
    /\ Len(c) <= 3 /\ c \in Seq([type: {"Deep"}, m: D] \cup [type: {"Opt"}, m: D \cup {none}])
    /\ Len(d) <= 1 /\ d \in Seq(D)

Init ==
    /\ got = 0
    /\ last_2 = [type |-> "W"]
    /\ pc = "start"
    /\ c = <<>>
    /\ d = <<>>
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}
    /\ matched_4 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Deep" /\ e.msg.m.type = "V" /\ e.msg.m.k = 0 THEN {1} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Deep" /\ e.msg.m.type = "V" /\ e.msg.m.k = 1 THEN {1} ELSE {})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"d"} /\ e.msg.type = "V" /\ e.msg.k = 1 THEN {1} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "R" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Opt" /\ e.msg.m = none THEN {1} ELSE {})

S_start ==
    /\ pc = "start"
    /\ Len(c) < 3
    /\ LET new_c == Append(Append(c, [type |-> "Deep", m |-> [type |-> "W"]]), [type |-> "Deep", m |-> [type |-> "V", k |-> 1]])
       IN  /\ Len(Append(c, [type |-> "Deep", m |-> [type |-> "W"]])) < 3
           /\ Len(new_c) < 3
           /\ Len(d) < 1
           /\ pc' = "Done"
           /\ c' = Append(new_c, [type |-> "Opt", m |-> [type |-> "V", k |-> 0]])
           /\ d' = Append(d, [type |-> "V", k |-> 1])
           /\ UNCHANGED <<got, last_2>>
           /\ Record(<<[kind |-> "step", actor |-> "S", id |-> 1, name |-> "start"], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> [type |-> "Deep", m |-> [type |-> "W"]]], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> [type |-> "Deep", m |-> [type |-> "V", k |-> 1]]], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> [type |-> "Opt", m |-> [type |-> "V", k |-> 0]]], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "d", msg |-> [type |-> "V", k |-> 1]]>>, FALSE)

S_process ==
    \/ S_start

On_Deep ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Deep"
           /\ msg.m.type = "W"
           /\ got' = got + 1
           /\ c' = Tail(c)
           /\ UNCHANGED <<last_2, pc, d>>
           /\ Record(<<[kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

R_On_Deep ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Deep"
           /\ msg.m.type = "V"
           /\ got' = got + (msg.m.k + 1)
           /\ c' = Tail(c)
           /\ UNCHANGED <<last_2, pc, d>>
           /\ Record(<<[kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

On_Opt ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Opt"
           /\ msg.m # none
           /\ msg.m.type = "V"
           /\ msg.m.k = 0
           /\ got' = got + 3
           /\ c' = Tail(c)
           /\ UNCHANGED <<last_2, pc, d>>
           /\ Record(<<[kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

On_V ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ msg.type = "V"
           /\ last_2' = [type |-> "V", k |-> msg.k]
           /\ d' = Tail(d)
           /\ UNCHANGED <<got, pc, c>>
           /\ Record(<<[kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "d", msg |-> msg]>>, FALSE)

Next ==
    \/ S_process
    \/ On_Deep
    \/ R_On_Deep
    \/ On_Opt
    \/ On_V

Spec == Init /\ [][Next]_vars

\* all
\* Possible if TLC finds this violated.
all == TypeOK => ~(got = 6)

\* x
x == 1 \notin matched

\* y
y == 1 \notin matched_2

\* z
z == 1 \notin matched_3

\* w
w == 1 \notin matched_4

\* l
\* Possible if TLC finds this violated.
l == TypeOK => ~(last_2 = [type |-> "V", k |-> 1])
================================================================

---- fields_of_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
INVARIANT y
INVARIANT z
INVARIANT w

---- fields_of_copies_all.cfg: all
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT all

---- fields_of_copies_l.cfg: l
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT l
