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
\* The last of the results: each comes from the one before and an element.
Fold(seq, start, Step(_, _)) ==
    CHOOSE x \in {
        LET f[i \in 0..Len(s)] ==
            IF i = 0 THEN start ELSE CHOOSE y \in {Step(t, s[i]): t \in {f[i - 1]}}: TRUE
        IN  f[Len(s)]: s \in {SubSeq(seq, 1, Len(seq))}}: TRUE

VARIABLES n, l, who
vars == <<n, l, who>>

factorial(k) == Fold(Sorted(1..k, LAMBDA a, b: a < b), 1, LAMBDA t, i: t * i)
reversed(items) == Fold(items, <<>>, LAMBDA r, x: <<x>> \o r)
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

\* factorial
factorial_2 == n = 4 => factorial(n) = 24

\* nothing to do
nothing_to_do == factorial(0) = 1

\* in order
in_order == reversed(l) = <<1, 0, 2>>

\* a filter
a_filter == Fold(l, 0, LAMBDA t, x: IF x # n THEN (t * 10) + x ELSE t) = (IF n > 2 THEN 201 ELSE IF n = 0 THEN 21 ELSE IF n = 1 THEN 20 ELSE 1)

\* the result in the filter
the_result_in_the_filter == Fold([i \in 1..4 |-> i], 0, LAMBDA t, x: IF t < 3 THEN t + x ELSE t) = 3

\* two names
two_names == Fold(Sorted((1..3) \X (1..3), LAMBDA a, b: a[1] < b[1] \/ (a[1] = b[1] /\ a[2] < b[2])), {}, LAMBDA t, t_1: IF t_1[1] < t_1[2] THEN t \cup {(10 * t_1[1]) + t_1[2]} ELSE t) = {12, 13, 23}

\* a map
a_map == Fold(Sorted(DOMAIN ((3 :> 6) @@ (2 :> 5)), LAMBDA a, b: a < b), 0, LAMBDA t, k: (t * 10) + k) = 23

\* nested
nested == Fold(<<1, 2, 3>>, 0, LAMBDA t, i: t + Fold(Sorted(1..i, LAMBDA a, b: a < b), 0, LAMBDA u, j: u + j)) = 10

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
=====================================================

---- folds.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT factorial_2
INVARIANT nothing_to_do
INVARIANT in_order
INVARIANT a_filter
INVARIANT the_result_in_the_filter
INVARIANT two_names
INVARIANT a_map
INVARIANT nested
INVARIANT the_first_that_fits
INVARIANT with_a_filter
INVARIANT a_choice_of_names
INVARIANT no_choice
INVARIANT not_a_condition
