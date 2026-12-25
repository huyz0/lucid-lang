-------------------- MODULE rare_names --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

NameOrder == <<"zoe", "yan", "xia", "uma", "wim", "vic", "tom", "sam", "rob", "pam", "olga", "nia", "mia", "lea", "kim", "joe", "ian", "hal", "gus", "fay", "eve", "dan", "cat", "bob", "amy">>
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of a set as a sequence. TLC may compute an argument again
\* wherever its name is used, but not what a bound name stands for.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE

VARIABLES m, p, r, t, o, s, n
vars == <<m, p, r, t, o, s, n>>

TypeOK ==
    /\ m \in [{"nia", "mia"} -> {"lea", "kim"}]
    /\ p \in {"joe", "ian"} \X (0..1)
    /\ r \in [h: {"hal", "gus"}]
    /\ t \in [type: {"Tagged"}, s: {"fay", "eve"}] \cup [type: {"Untagged"}]
    /\ o \in {"dan", "cat"} \cup {none}
    /\ s \in SUBSET {"bob", "amy"}
    /\ n \in 0..3

Init ==
    /\ m = [x \in {"nia", "mia"} |-> "lea"]
    /\ p = <<"joe", 0>>
    /\ r = [h |-> "hal"]
    /\ t = [type |-> "Untagged"]
    /\ o = none
    /\ s = {}
    /\ n = 0

Fill ==
    /\ (\E k \in DOMAIN m: m[k] # "kim") = TRUE
    /\ LET new_s == s \cup {IF Cardinality(s) < 2 THEN Sorted({"bob", "amy"} \ s, LAMBDA a_1, b_1: Before(a_1, b_1))[1] ELSE "bob"}
           new_n == (((("wim" :> 1) @@ ("vic" :> 2))[Sorted({"wim", "vic"}, LAMBDA a_1, b_1: Before(b_1, a_1))[1]] + Len(<<"zoe", "yan">>)) + <<"xia", 1>>[2]) - 2
       IN  /\ m' = [m EXCEPT ![Sorted({"nia", "mia"} \ {k \in DOMAIN m: m[k] = "kim"}, LAMBDA a, b: Before(a, b))[1]] = "kim"]
           /\ s' = new_s
           /\ n' = new_n
           /\ UNCHANGED <<p, r, t, o>>

Turn ==
    /\ p' = [p EXCEPT ![1] = Sorted({"joe", "ian"} \ {p[1]}, LAMBDA a, b: Before(a, b))[1]]
    /\ r' = [r EXCEPT !.h = Sorted({"hal", "gus"} \ {r.h}, LAMBDA a_1, b_1: Before(b_1, a_1))[1]]
    /\ t' = [type |-> "Tagged", s |-> Sorted({"fay", "eve"}, LAMBDA a_2, b_2: Before(a_2, b_2))[1]]
    /\ o' = Sorted({"dan", "cat"} \ {d \in {"dan", "cat"}: d = o}, LAMBDA a_3, b_3: Before(a_3, b_3))[1]
    /\ UNCHANGED <<m, s, n>>

Next ==
    \/ Fill
    \/ Turn

Spec == Init /\ [][Next]_vars

\* list
list == Sorted({<<"zoe", "yan">>[1], <<"zoe", "yan">>[2], <<"xia", 1>>[1], ((1 :> "uma"))[1]}, LAMBDA a, b: Before(a, b))[1] = <<"zoe", "yan">>[1]

\* sets
sets == \E e \in {{"tom"}, {"tom", "sam"}}: "sam" \in e

\* mark
mark == [type |-> "Has", who |-> "rob"] # [type |-> "Bare"]

\* box
box == [b |-> "pam"].b # "olga"

\* kim
\* Possible if TLC finds this violated.
kim == TypeOK => ~(\A k \in DOMAIN m: m[k] = "kim")
==========================================================

---- rare_names.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT list
INVARIANT sets
INVARIANT mark
INVARIANT box

---- rare_names_kim.cfg: kim
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT kim
