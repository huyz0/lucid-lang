-------------------- MODULE pattern_value --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
W == 1..2

VARIABLES k, c, matched, matched_2, matched_3, matched_4
vars == <<k, c, matched, matched_2, matched_3, matched_4>>

TypeOK ==
    /\ k \in [W -> 0..2]
    /\ Len(c) <= 1 /\ c \in Seq([type: {"A"}, n: 0..1] \cup [type: {"B"}, who: W])

Init ==
    /\ k = [self \in W |-> 0]
    /\ c = <<>>
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}
    /\ matched_4 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "W" /\ e.id = 1 /\ e.msg.type = "B" /\ e.msg.who = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ k'[1] = 2 THEN {2} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "W" /\ e.id = 1 THEN {} ELSE matched \cap {1})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "W" /\ e.id = 2 /\ e.msg.type = "B" /\ e.msg.who = 2 THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ k'[2] = 2 THEN {2} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "W" /\ e.id = 2 THEN {} ELSE matched_2 \cap {1})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Snd" /\ e.actor = "W" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_3 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Snd" /\ e.actor = "W" /\ e.id = 2) THEN {2} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Snd" /\ e.actor = "W" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_4 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Snd" /\ e.actor = "W" /\ e.id = 2) THEN {2} ELSE {}) \cup (matched_4 \cap {1})

Snd(self) ==
    /\ k[self] < 2
    /\ Len(c) < 1
    /\ k' = [k EXCEPT ![self] = k[self] + 1]
    /\ c' = Append(c, [type |-> "B", who |-> self])
    /\ Record(<<[kind |-> "step", actor |-> "W", id |-> self, name |-> "Snd"], [kind |-> "send", actor |-> "W", id |-> self, channel |-> "c", msg |-> [type |-> "B", who |-> self]]>>, FALSE)

On_B(self) ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "B"
           /\ k' = [k EXCEPT ![self] = 0]
           /\ c' = Tail(c)
           /\ Record(<<[kind |-> "receive", actor |-> "W", id |-> self, channel |-> "c", msg |-> msg]>>, FALSE)

Next ==
    \/ \E self \in W: Snd(self)
    \/ \E self \in W: On_B(self)

Spec == Init /\ [][Next]_vars

\* b
b ==
    /\ 2 \notin matched
    /\ 2 \notin matched_2

\* c
c_2 == 2 \notin matched_3

\* scenario: d
\* Possible if TLC finds this violated.
scenario_d == TypeOK => 2 \notin matched_4
=============================================================

---- pattern_value.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT b
INVARIANT c_2

---- pattern_value_scenario_d.cfg: scenario: d
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_d
