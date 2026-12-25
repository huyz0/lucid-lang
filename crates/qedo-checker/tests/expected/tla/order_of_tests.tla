-------------------- MODULE order_of_tests --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* The members of a set as a sequence. TLC may compute an argument again
\* wherever its name is used, but not what a bound name stands for.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE

VARIABLES s, t, n, last_2
vars == <<s, t, n, last_2>>

TypeOK ==
    /\ s \in SUBSET BOOLEAN
    /\ t \in SUBSET (BOOLEAN \X (0..1))
    /\ n \in 0..3
    /\ last_2 \in BOOLEAN

Init ==
    /\ s = {TRUE}
    /\ t = {<<TRUE, 0>>}
    /\ n = 0
    /\ last_2 = FALSE

Add ==
    /\ s' = {FALSE, TRUE}
    /\ t' = {<<TRUE, 0>>, <<FALSE, 1>>, <<FALSE, 0>>}
    /\ UNCHANGED <<n, last_2>>

Go ==
    /\ LET new_n == (((IF FALSE \in s THEN ((n * 2) + (IF FALSE THEN 1 ELSE 0)) % 4 ELSE n) * 2) + (IF TRUE THEN 1 ELSE 0)) % 4
       IN  /\ n' = (IF TRUE \in s THEN new_n ELSE IF FALSE \in s THEN ((n * 2) + (IF FALSE THEN 1 ELSE 0)) % 4 ELSE n)
           /\ last_2' = (IF TRUE \in s THEN TRUE ELSE IF FALSE \in s THEN FALSE ELSE last_2)
           /\ UNCHANGED <<s, t>>

First_2 ==
    /\ n' = Sorted(t, LAMBDA a_1, b_1: (~a_1[1] /\ b_1[1]) \/ (a_1[1] = b_1[1] /\ a_1[2] < b_1[2]))[1][2]
    /\ last_2' = Sorted({TRUE} \cup s, LAMBDA a, b: ~a /\ b)[1]
    /\ UNCHANGED <<s, t>>

Next ==
    \/ Add
    \/ Go
    \/ First_2

Spec == Init /\ [][Next]_vars

\* last
last_3 == last_2 \/ n # 3

\* two
\* Possible if TLC finds this violated.
two == TypeOK => ~(n = 1 /\ last_2)
==============================================================

---- order_of_tests.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT last_3

---- order_of_tests_two.cfg: two
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT two
