-------------------- MODULE names_of_types --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

NameOrder == <<"apple", "pear", "nut", "oak", "lea", "kim", "joe", "ian", "hal", "gus", "fay", "eve", "dan", "cat", "tom">>
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of a set as a sequence. TLC may compute an argument again
\* wherever its name is used, but not what a bound name stands for.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE

VARIABLES m, p, r, t, o, x, f
vars == <<m, p, r, t, o, x, f>>

TypeOK ==
    /\ m \in [{"nut", "oak"} -> {"lea", "kim"}]
    /\ p \in {"joe", "ian"} \X (0..1)
    /\ r \in [h: {"hal", "gus"}]
    /\ t \in [type: {"Tagged"}, s: {"fay", "eve"}] \cup [type: {"Untagged"}]
    /\ o \in {"dan", "cat"} \cup {none}
    /\ x \in 0..0
    /\ f \in {"apple", "pear"}

Init ==
    /\ m = [x_1 \in {"nut", "oak"} |-> "lea"]
    /\ p = <<"joe", 0>>
    /\ r = [h |-> "hal"]
    /\ t = [type |-> "Untagged"]
    /\ o = none
    /\ x = 0
    /\ f = "pear"

Next_2 ==
    /\ p' = [p EXCEPT ![2] = 1 - p[2]]
    /\ f' = Sorted({"pear", "apple"} \ {f}, LAMBDA a, b: Before(a, b))[1]
    /\ UNCHANGED <<m, r, t, o, x>>

Next ==
    \/ Next_2

Spec == Init /\ [][Next]_vars

\* box
box == <<[b |-> "tom"]>>[x + 1] = [b |-> "tom"]

\* f
\* Possible if TLC finds this violated.
f_2 == TypeOK => ~(f = "apple")
==============================================================

---- names_of_types.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT box

---- names_of_types_f_2.cfg: f
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT f_2
