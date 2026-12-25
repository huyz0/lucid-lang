-------------------- MODULE copies_as_messages --------------------
\* Copies as messages
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
B == {"red", "blue"}
C == {"red", "blue"}

VARIABLES got, pc, c, d, k, matched, matched_2
vars == <<got, pc, c, d, k, matched, matched_2>>

TypeOK ==
    /\ got \in 0..9
    /\ Len(c) <= 3 /\ c \in Seq([type: {"Bee"}, b: C] \cup [type: {"End"}])
    /\ Len(d) <= 2 /\ d \in Seq(B)
    /\ k \in 0..3

Init ==
    /\ got = 0
    /\ pc = "start"
    /\ c = <<>>
    /\ d = <<>>
    /\ k = 0
    /\ matched = {}
    /\ matched_2 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "R" /\ e.id = 1 /\ e.channel \in {"d"} /\ e.msg = "red" THEN {1} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "R" /\ e.id = 1 /\ e.channel \in {"d"} /\ e.msg = "blue" THEN {1} ELSE {})

S_start ==
    /\ pc = "start"
    /\ Len(c) < 3
    /\ Len(d) < 2
    /\ Len(Append(d, "blue")) < 2
    /\ Len(Append(c, [type |-> "Bee", b |-> "red"])) < 3
    /\ LET event == [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> [type |-> "Bee", b |-> "red"]]
           event_1 == [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "d", msg |-> "blue"]
           event_2 == [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "d", msg |-> "red"]
           event_3 == [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> [type |-> "End"]]
           test == event.kind = "send" /\ event.actor = "S" /\ event.id = 1 /\ event.channel \in {"d"} /\ event.msg = "blue"
           test_1 == event_1.kind = "send" /\ event_1.actor = "S" /\ event_1.id = 1 /\ event_1.channel \in {"d"} /\ event_1.msg = "blue"
       IN  /\ (test => Assert((k + 1) \in 0..3, "k would leave its type"))
           /\ LET test_2 == event_2.kind = "send" /\ event_2.actor = "S" /\ event_2.id = 1 /\ event_2.channel \in {"d"} /\ event_2.msg = "blue"
              IN  /\ (test_1 => Assert(((IF test THEN k + 1 ELSE k) + 1) \in 0..3, "k would leave its type"))
                  /\ LET test_3 == event_3.kind = "send" /\ event_3.actor = "S" /\ event_3.id = 1 /\ event_3.channel \in {"d"} /\ event_3.msg = "blue"
                         new_k == (IF test_2 THEN (IF test_1 THEN (IF test THEN k + 1 ELSE k) + 1 ELSE IF test THEN k + 1 ELSE k) + 1 ELSE IF test_1 THEN (IF test THEN k + 1 ELSE k) + 1 ELSE IF test THEN k + 1 ELSE k) + 1
                     IN  /\ (test_2 => Assert(((IF test_1 THEN (IF test THEN k + 1 ELSE k) + 1 ELSE IF test THEN k + 1 ELSE k) + 1) \in 0..3, "k would leave its type"))
                         /\ pc' = "Done"
                         /\ c' = Append(Append(c, [type |-> "Bee", b |-> "red"]), [type |-> "End"])
                         /\ d' = Append(Append(d, "blue"), "red")
                         /\ k' = (IF test_3 THEN new_k ELSE IF test_2 THEN (IF test_1 THEN (IF test THEN k + 1 ELSE k) + 1 ELSE IF test THEN k + 1 ELSE k) + 1 ELSE IF test_1 THEN (IF test THEN k + 1 ELSE k) + 1 ELSE IF test THEN k + 1 ELSE k)
                         /\ UNCHANGED got
                         /\ Record(<<[kind |-> "step", actor |-> "S", id |-> 1, name |-> "start"], event, event_1, event_2, event_3>>, FALSE)

S_process ==
    \/ S_start

On_Bee ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Bee"
           /\ msg.b = "red"
           /\ LET event == [kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "c", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"c"} /\ event.msg.type = "Bee" /\ event.msg.b = "red"
              IN  /\ got' = got + 1
                  /\ c' = Tail(c)
                  /\ k' = (IF test THEN k + 1 ELSE k)
                  /\ UNCHANGED <<pc, d>>
                  /\ Record(<<event>>, FALSE)

On_red ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ msg = "red"
           /\ LET event == [kind |-> "receive", actor |-> "R", id |-> 1, channel |-> "d", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "R" /\ event.id = 1 /\ event.channel \in {"c"} /\ event.msg.type = "Bee" /\ event.msg.b = "red"
              IN  /\ got' = got + 3
                  /\ d' = Tail(d)
                  /\ k' = (IF test THEN k + 1 ELSE k)
                  /\ UNCHANGED <<pc, c>>
                  /\ Record(<<event>>, FALSE)

Ignore ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "End"
           /\ c' = Tail(c)
           /\ UNCHANGED <<got, pc, d, k>>
           /\ Record(<<>>, FALSE)

R_Ignore ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ msg = "blue"
           /\ d' = Tail(d)
           /\ UNCHANGED <<got, pc, c, k>>
           /\ Record(<<>>, FALSE)

Next ==
    \/ S_process
    \/ On_Bee
    \/ On_red
    \/ Ignore
    \/ R_Ignore

Spec == Init /\ [][Next]_vars

\* m: assertion
m_assertion == k < 3

\* all
\* Possible if TLC finds this violated.
all == TypeOK => ~(got = 4)

\* e
e_2 == 1 \notin matched

\* f
f == 1 \notin matched_2
==================================================================

---- copies_as_messages.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT m_assertion
INVARIANT e_2
INVARIANT f

---- copies_as_messages_all.cfg: all
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT all
