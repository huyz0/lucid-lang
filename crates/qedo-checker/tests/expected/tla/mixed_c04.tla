-------------------- MODULE mixed_c04 --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 0.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE

VARIABLES x, ids, was_x, matched
vars == <<x, ids, was_x, matched>>

TypeOK ==
    /\ x \in 0..2
    /\ ids \in SUBSET (1..2)

Init ==
    /\ x = 0
    /\ ids = {}
    /\ was_x = x
    /\ matched = (IF \A i \in 1..0: x = i THEN {1} ELSE {})

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_x' = x
    /\ matched' = (IF \A i \in 1..0: x' = i THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E i \in 1..0: x' = i) THEN {2} ELSE {})

A ==
    /\ x' = (x + 1) % 3
    /\ ids' = 1..0
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, FALSE)

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* a
a == x = was_x \/ (\A i \in 1..0: x # i)

\* b
b == [][Sum([i \in 1..0 |-> i * x']) = Sum([i \in 1..0 |-> i * x])]_vars

\* c
c == [][Cardinality({i \in 1..0: i = x'}) = Cardinality({i \in 1..0: i = x})]_vars

\* d
d == 2 \notin matched

\* e
\* Possible if TLC finds this violated.
e == TypeOK => ~(\A i \in 1..0: x = i)

\* f
f == (\A i \in 1..0: x = i) = TRUE

\* g
g == (\A i \in 1..0: 5 < i) = TRUE

\* h
h == \A i \in 1..0: 5 < i

\* i
i_2 == \E i \in 1..0: 5 < i

\* j
\* Possible if TLC finds this violated.
j == TypeOK => ~(\E i \in 1..0: 5 < i)
=========================================================

---- mixed_c04.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
INVARIANT d
INVARIANT h
INVARIANT i_2
PROPERTY b
PROPERTY c
PROPERTY f
PROPERTY g

---- mixed_c04_e.cfg: e
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT e

---- mixed_c04_j.cfg: j
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT j
-------------------- MODULE mixed_c04 --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 1.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE

VARIABLES x, ids, was_x, matched
vars == <<x, ids, was_x, matched>>

TypeOK ==
    /\ x \in 0..2
    /\ ids \in SUBSET (1..2)

Init ==
    /\ x = 0
    /\ ids = {}
    /\ was_x = x
    /\ matched = (IF \A i \in 1..1: x = i THEN {1} ELSE {})

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_x' = x
    /\ matched' = (IF \A i \in 1..1: x' = i THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E i \in 1..1: x' = i) THEN {2} ELSE {})

A ==
    /\ x' = (x + 1) % 3
    /\ ids' = 1..1
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, FALSE)

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* a
a == x = was_x \/ (\A i \in 1..1: x # i)

\* b
b == [][Sum([i \in 1..1 |-> i * x']) = Sum([i \in 1..1 |-> i * x])]_vars

\* c
c == [][Cardinality({i \in 1..1: i = x'}) = Cardinality({i \in 1..1: i = x})]_vars

\* d
d == 2 \notin matched

\* e
\* Possible if TLC finds this violated.
e == TypeOK => ~(\A i \in 1..1: x = i)

\* f
f == (\A i \in 1..1: x = i) = TRUE

\* g
g == (\A i \in 1..1: i > 5) = TRUE

\* h
h == \A i \in 1..1: i > 5

\* i
i_2 == \E i \in 1..1: i > 5

\* j
\* Possible if TLC finds this violated.
j == TypeOK => ~(\E i \in 1..1: i > 5)
=========================================================

---- mixed_c04.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
INVARIANT d
INVARIANT h
INVARIANT i_2
PROPERTY b
PROPERTY c
PROPERTY f
PROPERTY g

---- mixed_c04_e.cfg: e
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT e

---- mixed_c04_j.cfg: j
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT j
