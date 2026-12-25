-------------------- MODULE folds --------------------
\* Folds
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

NameOrder == <<"ana", "ben", "eve">>
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of a set as a sequence. TLC may compute an argument again
\* wherever its name is used, but not what a bound name stands for.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE
\* The first element of a sequence that fits. SubSeq computes all elements.
First(seq, Fits(_)) ==
    CHOOSE x \in {
        s[CHOOSE i \in DOMAIN s: Fits(s[i]) /\ \A j \in 1..(i - 1): ~Fits(s[j])]:
            s \in {SubSeq(seq, 1, Len(seq))}}: TRUE

VARIABLES n, l, who
vars == <<n, l, who>>

one_of(s) == First(Sorted(s, LAMBDA a, b: Before(a, b)), LAMBDA x: TRUE)

TypeOK ==
    /\ n \in 0..4
    /\ Len(l) <= 3 /\ l \in Seq(0..4)
    /\ who \in SUBSET {"ana", "ben", "eve"}

Init ==
    /\ n \in 0..4
    /\ l = <<2, 0, 1>>
    /\ who = {}

Add ==
    /\ \E p \in {"ana", "ben", "eve"}:
         /\ who' = who \cup {p}
         /\ UNCHANGED <<n, l>>

Next ==
    \/ Add

Spec == Init /\ [][Next]_vars

\* the first that fits
the_first_that_fits == First([i \in 1..5 |-> i - 1], LAMBDA x: x * x > n) = (IF n = 0 THEN 1 ELSE IF n < 4 THEN 2 ELSE 3)

\* with a filter
with_a_filter == First(l, LAMBDA x: x < 2 /\ TRUE) = 0

\* a choice of names
a_choice_of_names == who = {} \/ one_of(who) \in who

\* no choice
no_choice == one_of(who) \in {"ana", "ben", "eve"}

\* not a condition
not_a_condition == First(l, LAMBDA x: x) = 0

\* Left out: "factorial": `fold` is not supported yet.

\* Left out: "nothing to do": `fold` is not supported yet.

\* Left out: "in order": `fold` is not supported yet.

\* Left out: "a filter": `fold` is not supported yet.

\* Left out: "the result in the filter": `fold` is not supported yet.

\* Left out: "two names": `fold` is not supported yet.

\* Left out: "a map": `fold` is not supported yet.

\* Left out: "nested": `fold` is not supported yet.
=====================================================

---- folds.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT the_first_that_fits
INVARIANT with_a_filter
INVARIANT a_choice_of_names
INVARIANT no_choice
INVARIANT not_a_condition

---- left out: factorial: `fold` is not supported yet

---- left out: nothing to do: `fold` is not supported yet

---- left out: in order: `fold` is not supported yet

---- left out: a filter: `fold` is not supported yet

---- left out: the result in the filter: `fold` is not supported yet

---- left out: two names: `fold` is not supported yet

---- left out: a map: `fold` is not supported yet

---- left out: nested: `fold` is not supported yet
