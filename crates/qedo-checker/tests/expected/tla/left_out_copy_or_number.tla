-------------------- MODULE left_out_copy_or_number --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 1.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == {1}

VARIABLES x, c, d, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6
vars == <<x, c, d, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6>>

TypeOK ==
    /\ x \in 0..1
    /\ Len(c) <= 1 /\ c \in Seq([type: {"Who"}, w: {1}] \cup [type: {"Hi"}, n: 0..2] \cup [type: {"Paint"}, c: {"red", "green"}])
    /\ Len(d) <= 1 /\ d \in Seq({1})

Init ==
    /\ x = 0
    /\ c = <<>>
    /\ d = <<>>
    /\ last = [events |-> <<>>]
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}
    /\ matched_4 = {}
    /\ matched_5 = {}
    /\ matched_6 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Who" /\ e.msg.w = 1 THEN {1} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {} /\ e.msg = 0 THEN {1} ELSE {})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"d"} /\ e.msg = 1 THEN {1} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 1 THEN {1} ELSE {})
    /\ matched_5' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"d"} /\ e.msg = e.id THEN {1} ELSE {})
    /\ matched_6' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" THEN {1} ELSE {}) \cup (IF 1 \in matched_6 /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi") THEN {2} ELSE {}) \cup (matched_6 \cap {1})

Name(self) ==
    /\ Len(c) < 1
    /\ c' = Append(c, [type |-> "Who", w |-> 1])
    /\ UNCHANGED <<x, d>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Name"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "c", msg |-> [type |-> "Who", w |-> 1]]>>, FALSE)

Copy(self) ==
    /\ Len(d) < 1
    /\ d' = Append(d, 1)
    /\ UNCHANGED <<x, c>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Copy"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "d", msg |-> 1]>>, FALSE)

Number(self) ==
    /\ Len(c) < 1
    /\ c' = Append(c, [type |-> "Hi", n |-> 1])
    /\ UNCHANGED <<x, d>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Number"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "c", msg |-> [type |-> "Hi", n |-> 1]]>>, FALSE)

On__(self) ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ x' = 0
           /\ c' = Tail(c)
           /\ UNCHANGED d
           /\ Record(<<[kind |-> "receive", actor |-> "A", id |-> self, channel |-> "c", msg |-> msg]>>, FALSE)

A_On__(self) ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ x' = 0
           /\ d' = Tail(d)
           /\ UNCHANGED c
           /\ Record(<<[kind |-> "receive", actor |-> "A", id |-> self, channel |-> "d", msg |-> msg]>>, FALSE)

Next ==
    \/ \E self \in A: Name(self)
    \/ \E self \in A: Copy(self)
    \/ \E self \in A: Number(self)
    \/ \E self \in A: On__(self)
    \/ \E self \in A: A_On__(self)

Spec == Init /\ [][Next]_vars

\* for each message
for_each_message ==
    /\ 1 \notin matched_2
    /\ 1 \notin matched_3

\* the copy
the_copy == 1 \notin matched_5

\* again
again == 2 \notin matched_6

\* Left out: "a constant": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "for each": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "for each number": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "all": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "a name": this mixes different kinds of values, which TLA+ tools cannot compare.

\* Left out: "not a name": this mixes different kinds of values, which TLA+ tools cannot compare.
=======================================================================

---- left_out_copy_or_number.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT for_each_message
INVARIANT the_copy
INVARIANT again

---- left out: a constant: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: for each: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: for each number: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: all: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: a name: this mixes different kinds of values, which TLA+ tools cannot compare

---- left out: not a name: this mixes different kinds of values, which TLA+ tools cannot compare
-------------------- MODULE left_out_copy_or_number --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 2.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2

VARIABLES x, c, d, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7
vars == <<x, c, d, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7>>

TypeOK ==
    /\ x \in 0..1
    /\ Len(c) <= 1 /\ c \in Seq([type: {"Who"}, w: A] \cup [type: {"Hi"}, n: 0..2] \cup [type: {"Paint"}, c: {"red", "green"}])
    /\ Len(d) <= 1 /\ d \in Seq(A)

Init ==
    /\ x = 0
    /\ c = <<>>
    /\ d = <<>>
    /\ last = [events |-> <<>>]
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}
    /\ matched_4 = {}
    /\ matched_5 = {}
    /\ matched_6 = {}
    /\ matched_7 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Who" /\ e.msg.w = 1 THEN {1} ELSE {})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Who" /\ e.msg.w = 1 THEN {1} ELSE {})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {} /\ e.msg = 0 THEN {1} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"d"} /\ e.msg = 1 THEN {1} ELSE {})
    /\ matched_5' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" /\ e.msg.n = 1 THEN {1} ELSE {})
    /\ matched_6' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"d"} /\ e.msg = e.id THEN {1} ELSE {})
    /\ matched_7' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi" THEN {1} ELSE {}) \cup (IF 1 \in matched_7 /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.channel \in {"c"} /\ e.msg.type = "Hi") THEN {2} ELSE {}) \cup (matched_7 \cap {1})

Name(self) ==
    /\ Len(c) < 1
    /\ c' = Append(c, [type |-> "Who", w |-> 1])
    /\ UNCHANGED <<x, d>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Name"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "c", msg |-> [type |-> "Who", w |-> 1]]>>, FALSE)

Copy(self) ==
    /\ Len(d) < 1
    /\ d' = Append(d, 1)
    /\ UNCHANGED <<x, c>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Copy"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "d", msg |-> 1]>>, FALSE)

Number(self) ==
    /\ Len(c) < 1
    /\ c' = Append(c, [type |-> "Hi", n |-> 1])
    /\ UNCHANGED <<x, d>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Number"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "c", msg |-> [type |-> "Hi", n |-> 1]]>>, FALSE)

On__(self) ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ x' = 0
           /\ c' = Tail(c)
           /\ UNCHANGED d
           /\ Record(<<[kind |-> "receive", actor |-> "A", id |-> self, channel |-> "c", msg |-> msg]>>, FALSE)

A_On__(self) ==
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ x' = 0
           /\ d' = Tail(d)
           /\ UNCHANGED c
           /\ Record(<<[kind |-> "receive", actor |-> "A", id |-> self, channel |-> "d", msg |-> msg]>>, FALSE)

Next ==
    \/ \E self \in A: Name(self)
    \/ \E self \in A: Copy(self)
    \/ \E self \in A: Number(self)
    \/ \E self \in A: On__(self)
    \/ \E self \in A: A_On__(self)

Spec == Init /\ [][Next]_vars

\* a constant
a_constant == 1 \notin matched

\* for each message
for_each_message ==
    /\ 1 \notin matched_3
    /\ 1 \notin matched_4

\* the copy
the_copy == 1 \notin matched_6

\* again
again == 2 \notin matched_7

\* Left out: "for each": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "for each number": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "all": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "a name": this mixes different kinds of values, which TLA+ tools cannot compare.

\* Left out: "not a name": this mixes different kinds of values, which TLA+ tools cannot compare.
=======================================================================

---- left_out_copy_or_number.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT a_constant
INVARIANT for_each_message
INVARIANT the_copy
INVARIANT again

---- left out: for each: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: for each number: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: all: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: a name: this mixes different kinds of values, which TLA+ tools cannot compare

---- left out: not a name: this mixes different kinds of values, which TLA+ tools cannot compare
