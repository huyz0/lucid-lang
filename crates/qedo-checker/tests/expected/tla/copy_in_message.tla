-------------------- MODULE copy_in_message --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2
B == {"red", "green"}

VARIABLES x, c, p, matched, matched_2, matched_3, matched_4
vars == <<x, c, p, matched, matched_2, matched_3, matched_4>>

TypeOK ==
    /\ x \in 0..1
    /\ Len(c) <= 1 /\ c \in Seq([type: {"Hi"}, n: 0..2] \cup [type: {"Bee"}, b: B])
    /\ p \in 1..2

Init ==
    /\ x = 0
    /\ c = <<>>
    /\ p = 1
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}
    /\ matched_4 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "B" /\ e.id = "red" /\ e.msg.type = "Bee" /\ e.msg.b = "red" THEN {1} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 2 /\ e.msg.type = "Hi" /\ e.msg.n = 2 THEN {1} ELSE {})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "B" /\ e.id = "red" /\ e.msg.type = "Bee" /\ e.msg.b = "red" THEN {1} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "B" /\ e.id = "red" /\ e.msg.type = "Bee" /\ e.msg.b = "green" THEN {1} ELSE {})

S(self) ==
    /\ Len(c) < 1
    /\ c' = Append(c, [type |-> "Hi", n |-> 1])
    /\ UNCHANGED <<x, p>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "S"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "c", msg |-> [type |-> "Hi", n |-> 1]]>>, FALSE)

On__(self) ==
    /\ c # <<>>
    /\ LET msg == Head(c)
           event == [kind |-> "receive", actor |-> "A", id |-> self, channel |-> "c", msg |-> msg]
           test == event.kind = "receive" /\ event.actor = "A"
       IN  /\ (test => Assert(~(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "A" /\ e.id = event.id /\ e.msg.type = "Hi" /\ e.msg.n = event.id) \/ event.id = 1, "assertion on line 18 failed")) = TRUE
           /\ (test => Assert(~(\E e \in Elems(<<event>>): e.kind = "receive" /\ e.actor = "A" /\ e.id = p /\ e.msg.type = "Hi" /\ e.msg.n = p) \/ event.id = 1, "assertion on line 19 failed")) = TRUE
           /\ LET test_1 == event.kind = "receive" /\ event.actor = "A" /\ event.msg.type = "Hi" /\ event.msg.n = event.id
              IN  /\ (test_1 => Assert(event.id = 1, "assertion on line 21 failed"))
                  /\ x' = 0
                  /\ c' = Tail(c)
                  /\ UNCHANGED p
                  /\ Record(<<event>>, FALSE)

BB(self) ==
    /\ Len(c) < 1
    /\ c' = Append(c, [type |-> "Bee", b |-> self])
    /\ UNCHANGED <<x, p>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "BB"], [kind |-> "send", actor |-> "B", id |-> self, channel |-> "c", msg |-> [type |-> "Bee", b |-> self]]>>, FALSE)

Next ==
    \/ \E self \in A: S(self)
    \/ \E self \in A: On__(self)
    \/ \E self \in B: BB(self)

Spec == Init /\ [][Next]_vars

\* a
a == 1 \notin matched

\* b
b_2 == 1 \notin matched_2

\* c
c_2 == 1 \notin matched_3

\* d
d == 1 \notin matched_4
===============================================================

---- copy_in_message.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT a
INVARIANT b_2
INVARIANT c_2
INVARIANT d
