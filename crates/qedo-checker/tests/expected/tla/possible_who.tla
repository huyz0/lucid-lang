-------------------- MODULE possible_who --------------------
\* Possible for whom
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
P == 1..2

VARIABLES who, l, t, v, last, matched
vars == <<who, l, t, v, last, matched>>

Can_P_Go(self) ==
    /\ v[self] < 2
    /\ (v[self] + 1) \in 0..2

TypeOK ==
    /\ who \in P \cup {none}
    /\ Len(l) <= 3 /\ l \in Seq(0..2)
    /\ t \in [P -> P \cup {none}]
    /\ v \in [P -> 0..2]

Init ==
    /\ who = none
    /\ l = <<0, 1, 2>>
    /\ t = [self \in P |-> none]
    /\ v = [self \in P |-> 0]
    /\ last = [events |-> <<>>]
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "P" /\ e.id = who' THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "P" /\ e.id = who') THEN {2} ELSE {}) \cup (matched \cap {1})

Set ==
    /\ \E p \in P:
         /\ who' = p
         /\ UNCHANGED <<l, t, v>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Set"]>>, FALSE)

Go(self) ==
    /\ v[self] < 2
    /\ v' = [v EXCEPT ![self] = v[self] + 1]
    /\ UNCHANGED <<who, l, t>>
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Go"]>>, FALSE)

Aim(self) ==
    /\ t' = [t EXCEPT ![self] = 3 - self]
    /\ v' = [v EXCEPT ![self] = 0]
    /\ UNCHANGED <<who, l>>
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Aim"]>>, FALSE)

Off(self) ==
    /\ t' = [t EXCEPT ![self] = none]
    /\ UNCHANGED <<who, l, v>>
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Off"]>>, FALSE)

Next ==
    \/ Set
    \/ \E self \in P: Go(self)
    \/ \E self \in P: Aim(self)
    \/ \E self \in P: Off(self)

Spec == Init /\ [][Next]_vars

\* a
a == who = none \/ (\E c \in P: Can_P_Go(c) /\ c = who) \/ v[who] = 2

\* b
b == \A p \in P: t[p] # none => ((\E c \in P: Can_P_Go(c) /\ c = t[p]) \/ v[t[p]] = 2)

\* c
c_2 == (\E c \in P: Can_P_Go(c) /\ c = (IF l[2] \in P THEN l[2] ELSE Assert(FALSE, "there is no such copy of P"))) \/ v[1] = 2

\* d
d == t[1] = 2 => (\E c \in P: Can_P_Go(c) /\ c = t[1])

\* e
e_2 == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "P" /\ e.id = who) => who # none

\* f
f == 2 \notin matched

\* g
g == FALSE => who # none
============================================================

---- possible_who.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
INVARIANT b
INVARIANT c_2
INVARIANT d
INVARIANT e_2
INVARIANT f
INVARIANT g
