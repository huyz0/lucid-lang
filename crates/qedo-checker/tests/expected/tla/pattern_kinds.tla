-------------------- MODULE pattern_kinds --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
P == {"a", "b"}
Q == 1..2

VARIABLES n, g, work, idle, nums, sets, refs, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8
vars == <<n, g, work, idle, nums, sets, refs, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8>>

TypeOK ==
    /\ n \in 0..1
    /\ g \in 0..1
    /\ Len(work) <= 1 /\ work \in Seq([type: {"Go"}, n: 0..1] \cup [type: {"No"}])
    /\ Len(idle) <= 1 /\ idle \in Seq(P)
    /\ Len(nums) <= 1 /\ nums \in Seq(0..2)
    /\ Len(sets) <= 1 /\ sets \in Seq(SUBSET (0..1))
    /\ Len(refs) <= 1 /\ refs \in Seq(Q)

Init ==
    /\ n = 0
    /\ g = 0
    /\ work = <<>>
    /\ idle = <<>>
    /\ nums = <<>>
    /\ sets = <<>>
    /\ refs = <<>>
    /\ last = [events |-> <<>>]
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
    /\ last' = [events |-> events]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"work"} /\ e.msg.type = "Go" /\ e.msg.n = 0 THEN {1} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"refs"} /\ e.msg = 1 THEN {1} ELSE {})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"refs"} /\ e.msg = 2 THEN {1} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"nums"} /\ e.msg = 2 THEN {1} ELSE {})
    /\ matched_5' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"nums"} /\ e.msg = 1 THEN {1} ELSE {})
    /\ matched_6' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"sets"} /\ e.msg = {1} THEN {1} ELSE {})
    /\ matched_7' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"idle"} /\ e.msg = "a" THEN {1} ELSE {})
    /\ matched_8' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_8 /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1) THEN {2} ELSE {}) \cup (matched_8 \cap {1})

Tell(self) ==
    /\ n = 0
    /\ Len(idle) < 1
    /\ n' = 1
    /\ idle' = Append(idle, self)
    /\ UNCHANGED <<g, work, nums, sets, refs>>
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Tell"], [kind |-> "send", actor |-> "P", id |-> self, channel |-> "idle", msg |-> self]>>, FALSE)

Count(self) ==
    /\ n = 0
    /\ Len(nums) < 1
    /\ Len(sets) < 1
    /\ Len(refs) < 1
    /\ n' = 1
    /\ nums' = Append(nums, 1)
    /\ sets' = Append(sets, {1})
    /\ refs' = Append(refs, 2)
    /\ UNCHANGED <<g, work, idle>>
    /\ Record(<<[kind |-> "step", actor |-> "Q", id |-> self, name |-> "Count"], [kind |-> "send", actor |-> "Q", id |-> self, channel |-> "nums", msg |-> 1], [kind |-> "send", actor |-> "Q", id |-> self, channel |-> "sets", msg |-> {1}], [kind |-> "send", actor |-> "Q", id |-> self, channel |-> "refs", msg |-> 2]>>, FALSE)

On_p ==
    /\ idle # <<>>
    /\ LET msg == Head(idle)
       IN  /\ Len(work) < 1
           /\ g' = (IF msg = "a" THEN 1 ELSE IF TRUE THEN 0 ELSE g)
           /\ work' = Append(work, [type |-> "Go", n |-> 1])
           /\ idle' = Tail(idle)
           /\ UNCHANGED <<n, nums, sets, refs>>
           /\ Record(<<[kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "idle", msg |-> msg], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "work", msg |-> [type |-> "Go", n |-> 1]]>>, FALSE)

On_Go ==
    /\ work # <<>>
    /\ LET msg == Head(work)
       IN  /\ msg.type = "Go"
           /\ msg.n = 1
           /\ work' = Tail(work)
           /\ UNCHANGED <<n, g, idle, nums, sets, refs>>
           /\ Record(<<[kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "work", msg |-> msg]>>, FALSE)

On_x ==
    /\ nums # <<>>
    /\ LET msg == Head(nums)
       IN  /\ msg = 1
           /\ nums' = Tail(nums)
           /\ UNCHANGED <<n, g, work, idle, sets, refs>>
           /\ Record(<<[kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "nums", msg |-> msg]>>, FALSE)

S_On_x ==
    /\ refs # <<>>
    /\ LET msg == Head(refs)
       IN  /\ msg = 2
           /\ refs' = Tail(refs)
           /\ UNCHANGED <<n, g, work, idle, nums, sets>>
           /\ Record(<<[kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "refs", msg |-> msg]>>, FALSE)

S_On_x_2 ==
    /\ sets # <<>>
    /\ LET msg == Head(sets)
       IN  /\ msg = {1}
           /\ sets' = Tail(sets)
           /\ UNCHANGED <<n, g, work, idle, nums, refs>>
           /\ Record(<<[kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "sets", msg |-> msg]>>, FALSE)

Next ==
    \/ \E self \in P: Tell(self)
    \/ \E self \in Q: Count(self)
    \/ On_p
    \/ On_Go
    \/ On_x
    \/ S_On_x
    \/ S_On_x_2

Spec == Init /\ [][Next]_vars

\* union
union == 1 \notin matched

\* copy
copy == 1 \notin matched_2

\* the other
the_other == 1 \notin matched_3

\* number
number == 1 \notin matched_4

\* one
one == 1 \notin matched_5

\* set
set == 1 \notin matched_6

\* name
name == 1 \notin matched_7

\* any
any == 2 \notin matched_8

\* last
last_2 == (\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"refs"} /\ e.msg = 1) => g = 1

\* g
g_2 == g = 0
=============================================================

---- pattern_kinds.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT union
INVARIANT copy
INVARIANT the_other
INVARIANT number
INVARIANT one
INVARIANT set
INVARIANT name
INVARIANT any
INVARIANT last_2
INVARIANT g_2
