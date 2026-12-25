-------------------- MODULE left_out --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

NameOrder == <<"pale", "dark">>
Elems(s) == {s[i]: i \in DOMAIN s}
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of a set as a sequence. TLC may compute an argument again
\* wherever its name is used, but not what a bound name stands for.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE

VARIABLES x, row, pairs, far
vars == <<x, row, pairs, far>>

down(n_1) == IF n_1 = 0 THEN 0 ELSE x + n_1

TypeOK ==
    /\ x \in 0..2
    /\ Len(row) <= 2 /\ row \in Seq(0..2)
    /\ pairs \in SUBSET ((0..1) \X {"pale", "dark"})
    /\ far \in SUBSET ([type: {"Data"}, n: 0..1] \cup [type: {"Quiet"}])

Init ==
    /\ x = 0
    /\ row = <<>>
    /\ pairs = {}
    /\ far = {[type |-> "Quiet"]}

A ==
    /\ x' = (x + 1) % 3
    /\ row' = <<(x + 1) % 3>>
    /\ pairs' = {<<0, "dark">>, <<1, "pale">>}
    /\ far' = {[type |-> "Data", n |-> 1], [type |-> "Quiet"]}

Next ==
    \/ A

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(A /\ ~ENABLED (A /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* order of pairs
order_of_pairs == pairs = {} \/ Sorted(pairs, LAMBDA a, b: a[1] < b[1] \/ (a[1] = b[1] /\ Before(a[2], b[2])))[1][1] = 0

\* map of a list
map_of_a_list == Len(row) = 0 \/ Cardinality(DOMAIN [k \in Elems(row) |-> 0]) = 1

\* map of pairs
map_of_pairs == Cardinality(DOMAIN [<<a, b>> \in (0..1) \X (0..1) |-> 0]) = 4

\* sum
sum == down(2) >= 2

\* Left out: "next": TLA+ has no `next`.

\* Left out: "until": TLA+ has no `until`.

\* Left out: "back": TLA+ cannot say that something stays possible.

\* Left out: "order of messages": this depends on the order of values that are not numbers or names.

\* Left out: "pairs of a list": a list made from pairs of a list has no counterpart in TLA+.
========================================================

---- left_out.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT order_of_pairs
INVARIANT map_of_a_list
INVARIANT map_of_pairs
INVARIANT sum

---- left out: next: TLA+ has no `next`

---- left out: until: TLA+ has no `until`

---- left out: back: TLA+ cannot say that something stays possible

---- left out: order of messages: this depends on the order of values that are not numbers or names

---- left out: pairs of a list: a list made from pairs of a list has no counterpart in TLA+
