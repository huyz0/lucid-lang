-------------------- MODULE empty_all --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 0.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
W == 1..2

VARIABLES x, d
vars == <<x, d>>

reached(n) == \A i \in 1..n: x = i

TypeOK ==
    /\ x \in 0..1
    /\ d \in [W -> BOOLEAN]

Init ==
    /\ x = 0
    /\ d = [self \in W |-> FALSE]

A ==
    /\ x' = 1 - x
    /\ UNCHANGED d

Never ==
    /\ ((\E r \in Elems(<<>>): r.a = 1) \/ (\E r \in {}: r[0] = 1)) = TRUE
    /\ x' = 1
    /\ UNCHANGED d

F(self) ==
    /\ ~d[self]
    /\ d' = [d EXCEPT ![self] = TRUE]
    /\ UNCHANGED x

Next ==
    \/ A
    \/ Never
    \/ \E self \in W: F(self)

\* A step that would change nothing counts as taken.
Fairness ==
    /\ (SF_vars(A) \/ []<>(ENABLED (A /\ UNCHANGED vars)))
    /\ WF_vars(Never /\ ~ENABLED (Never /\ UNCHANGED vars))
    /\ \A self \in W: WF_vars(F(self) /\ ~ENABLED (F(self) /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* ev
ev == <>((\A i \in 1..0: x = i) = TRUE /\ vars = vars)

\* to
to == x = 1 ~> ((\A i \in 1..0: x = i) = TRUE /\ vars = vars)

\* from
from == ((\E i \in 1..0: x = i) = TRUE /\ vars = vars) ~> x = 1

\* own
own == <>((\A i \in 1..0: d[i]) = TRUE /\ vars = vars)

\* def
def == <>(reached(0) = TRUE /\ vars = vars)

\* and
and == <>((\A i \in 1..0: x = i) = TRUE /\ vars = vars) /\ [](<>(x = 0))

\* not
not == <>((~(\E i \in 1..0: x # i)) = TRUE /\ vars = vars)

\* none
none_2 == <>((\E i \in 1..0: x = i) = TRUE /\ vars = vars)
=========================================================

---- empty_all.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY ev
PROPERTY to
PROPERTY from
PROPERTY own
PROPERTY def
PROPERTY and
PROPERTY not
PROPERTY none_2
-------------------- MODULE empty_all --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 1.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
W == 1..2

VARIABLES x, d
vars == <<x, d>>

reached(n) == \A i \in 1..n: x = i

TypeOK ==
    /\ x \in 0..1
    /\ d \in [W -> BOOLEAN]

Init ==
    /\ x = 0
    /\ d = [self \in W |-> FALSE]

A ==
    /\ x' = 1 - x
    /\ UNCHANGED d

Never ==
    /\ ((\E r \in Elems(<<>>): r.a = 1) \/ (\E r \in {}: r[0] = 1)) = TRUE
    /\ x' = 1
    /\ UNCHANGED d

F(self) ==
    /\ ~d[self]
    /\ d' = [d EXCEPT ![self] = TRUE]
    /\ UNCHANGED x

Next ==
    \/ A
    \/ Never
    \/ \E self \in W: F(self)

\* A step that would change nothing counts as taken.
Fairness ==
    /\ (SF_vars(A) \/ []<>(ENABLED (A /\ UNCHANGED vars)))
    /\ WF_vars(Never /\ ~ENABLED (Never /\ UNCHANGED vars))
    /\ \A self \in W: WF_vars(F(self) /\ ~ENABLED (F(self) /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* ev
ev == <>((\A i \in 1..1: x = i) = TRUE /\ vars = vars)

\* to
to == x = 1 ~> ((\A i \in 1..1: x = i) = TRUE /\ vars = vars)

\* from
from == ((\E i \in 1..1: x = i) = TRUE /\ vars = vars) ~> x = 1

\* own
own == <>((\A i \in 1..1: d[i]) = TRUE /\ vars = vars)

\* def
def == <>(reached(1) = TRUE /\ vars = vars)

\* and
and == <>((\A i \in 1..1: x = i) = TRUE /\ vars = vars) /\ [](<>(x = 0))

\* not
not == <>((~(\E i \in 1..1: x # i)) = TRUE /\ vars = vars)

\* none
none_2 == <>((\E i \in 1..1: x = i) = TRUE /\ vars = vars)
=========================================================

---- empty_all.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY ev
PROPERTY to
PROPERTY from
PROPERTY own
PROPERTY def
PROPERTY and
PROPERTY not
PROPERTY none_2
