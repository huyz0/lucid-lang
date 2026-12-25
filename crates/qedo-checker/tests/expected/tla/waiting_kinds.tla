-------------------- MODULE waiting_kinds --------------------
\* Waiting for all kinds of conditions
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE

VARIABLES a, b, got, some_items, few, row
vars == <<a, b, got, some_items, few, row>>

TypeOK ==
    /\ a \in 0..3
    /\ b \in 0..3
    /\ got \in [type: {"Ping"}] \cup [type: {"Pong"}, n: 0..3]
    /\ Len(some_items) <= 3 /\ some_items \in Seq(0..3)
    /\ few \in SUBSET (0..3)
    /\ row \in [n: 0..9, on: BOOLEAN]

Init ==
    /\ a = 1
    /\ b = 2
    /\ got = [type |-> "Ping"]
    /\ some_items = <<>>
    /\ few = {1}
    /\ row = [n |-> 0, on |-> FALSE]

Length ==
    /\ Len(some_items) = 3
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

AVariant ==
    /\ got = [type |-> "Pong", n |-> a]
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

ARecord ==
    /\ row = [n |-> b, on |-> TRUE]
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

ASet ==
    /\ 0 \in {a, b}
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

AList ==
    /\ <<a, b>> = <<b, a>>
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

ATuple ==
    /\ <<a, 1>> = <<1, b>>
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

Every ==
    /\ (\A k \in few: k > a)
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

HowMany ==
    /\ Sum([k \in few |-> k]) = 0
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

Minus ==
    /\ -a > 0
    /\ UNCHANGED <<a, b, got, some_items, few, row>>

Next ==
    \/ Length
    \/ AVariant
    \/ ARecord
    \/ ASet
    \/ AList
    \/ ATuple
    \/ Every
    \/ HowMany
    \/ Minus

Spec == Init /\ [][Next]_vars
=============================================================

---- waiting_kinds.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
