-------------------- MODULE pattern_values --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2

VARIABLES x, d, c, q, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8, matched_9, matched_10, matched_11, matched_12
vars == <<x, d, c, q, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8, matched_9, matched_10, matched_11, matched_12>>

TypeOK ==
    /\ x \in 0..1
    /\ Len(d) <= 1 /\ d \in Seq({"red", "green"})
    /\ Len(c) <= 1 /\ c \in Seq([type: {"Hi"}, n: 0..1])
    /\ q \in 1..2

Init ==
    /\ x = 1
    /\ d = <<>>
    /\ c = <<>>
    /\ q = 2
    /\ last = [events |-> <<>>]
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}
    /\ matched_4 = {}
    /\ matched_5 = {}
    /\ matched_6 = {}
    /\ matched_7 = {}
    /\ matched_8 = {}
    /\ matched_9 = {}
    /\ matched_10 = {}
    /\ matched_11 = {}
    /\ matched_12 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 0 THEN {1} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 1 THEN {1} ELSE {})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 0 THEN {1} ELSE {}) \cup (IF 1 \in matched_3 /\ x' # 0 THEN {2} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_4 /\ x' # 1 THEN {2} ELSE {})
    /\ matched_5' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_5 /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Hi") THEN {2} ELSE {}) \cup (matched_5 \cap {1})
    /\ matched_6' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 2 /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_6 /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 2 /\ e.channel \in {"c"} /\ e.msg.type = "Hi") THEN {2} ELSE {}) \cup (matched_6 \cap {1})
    /\ matched_7' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" THEN {1} ELSE {}) \cup (IF 1 \in matched_7 /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi") THEN {2} ELSE {}) \cup (matched_7 \cap {1})
    /\ matched_8' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = e.id THEN {1} ELSE {})
    /\ matched_9' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Paint" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_9 /\ (((\E e \in Elems(events): e.kind = "send" /\ e.actor = "A") /\ x' = 0) \/ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi")) THEN {2} ELSE {}) \cup (matched_9 \cap {1})
    /\ matched_10' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 1 THEN {1} ELSE {})
    /\ matched_11' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 2 /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 2 THEN {1} ELSE {})
    /\ matched_12' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Paint" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_12 /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "P" /\ e.id = 1 /\ e.channel \in {"d"} /\ e.msg = "green") THEN {2} ELSE {}) \cup (matched_12 \cap {1})

Paint ==
    /\ Len(d) < 1
    /\ d' = Append(d, "green")
    /\ UNCHANGED <<x, c, q>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Paint"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "d", msg |-> "green"]>>, FALSE)

Send(self) ==
    /\ Len(c) < 1
    /\ c' = Append(c, [type |-> "Hi", n |-> 1])
    /\ UNCHANGED <<x, d, q>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Send"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "c", msg |-> [type |-> "Hi", n |-> 1]]>>, FALSE)

On_Hi(self) ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Hi"
           /\ LET event == [kind |-> "receive", actor |-> "A", id |-> self, channel |-> "c", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "A"
              IN  /\ (test => Assert(~(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "A" /\ e.id = event.id /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = event.id) \/ event.id = 1, "assertion on line 22 failed")) = TRUE
                  /\ (test => Assert(~(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "A" /\ e.id = q /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = q), "assertion on line 23 failed")) = TRUE
                  /\ x' = msg.n
                  /\ c' = Tail(c)
                  /\ UNCHANGED <<d, q>>
                  /\ Record(<<event>>, FALSE)

On_green ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ msg = "green"
           /\ LET event == [kind |-> "receive", actor |-> "P", id |-> 1, channel |-> "d", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "A"
              IN  /\ (test => Assert(~(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "A" /\ e.id = event.id /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = event.id) \/ event.id = 1, "assertion on line 22 failed")) = TRUE
                  /\ (test => Assert(~(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "A" /\ e.id = q /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = q), "assertion on line 23 failed")) = TRUE
                  /\ x' = 1
                  /\ d' = Tail(d)
                  /\ UNCHANGED <<c, q>>
                  /\ Record(<<event>>, FALSE)

On_red ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ msg = "red"
           /\ LET event == [kind |-> "receive", actor |-> "P", id |-> 1, channel |-> "d", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "A"
              IN  /\ (test => Assert(~(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "A" /\ e.id = event.id /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = event.id) \/ event.id = 1, "assertion on line 22 failed")) = TRUE
                  /\ (test => Assert(~(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "A" /\ e.id = q /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = q), "assertion on line 23 failed")) = TRUE
                  /\ x' = 0
                  /\ d' = Tail(d)
                  /\ UNCHANGED <<c, q>>
                  /\ Record(<<event>>, FALSE)

Next ==
    \/ Paint
    \/ \E self \in A: Send(self)
    \/ \E self \in A: On_Hi(self)
    \/ On_green
    \/ On_red

Spec == Init /\ [][Next]_vars

\* it comes
it_comes ==
    /\ 1 \notin matched
    /\ 1 \notin matched_2

\* it is set
it_is_set ==
    /\ 2 \notin matched_3
    /\ 2 \notin matched_4

\* twice
twice ==
    /\ 2 \notin matched_5
    /\ 2 \notin matched_6

\* names of their own
names_of_their_own == 2 \notin matched_7

\* its number
its_number == 1 \notin matched_8

\* its number elsewhere
its_number_elsewhere == 2 \notin matched_9

\* its number of a copy
its_number_of_a_copy ==
    /\ 1 \notin matched_10
    /\ 1 \notin matched_11

\* all
all == \A k \in {0}: ~(\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = k)

\* some
\* Possible if TLC finds this violated.
some == TypeOK => ~(\E k \in {0}: \E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = k)

\* a parameter
a_parameter == ~(\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 0)

\* came
\* Possible if TLC finds this violated.
came == TypeOK => ~(\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 1)

\* hidden
hidden == 2 \notin matched_12
==============================================================

---- pattern_values.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT it_comes
INVARIANT it_is_set
INVARIANT twice
INVARIANT names_of_their_own
INVARIANT its_number
INVARIANT its_number_elsewhere
INVARIANT its_number_of_a_copy
INVARIANT all
INVARIANT a_parameter
INVARIANT hidden

---- pattern_values_some.cfg: some
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT some

---- pattern_values_came.cfg: came
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT came
