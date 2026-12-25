-------------------- MODULE left_out_kinds --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

RECURSIVE Closure(_)
Closure(set) ==
    CHOOSE C \in {
        IF p[2] \subseteq p[1] THEN p[1] ELSE Closure(p[1] \cup p[2]):
            p \in {
                <<R, {<<q[1][1], q[2][2]>>: q \in {q \in R \X R: q[1][2] = q[2][1]}}>>:
                    R \in {set}}}: TRUE

VARIABLES row, line, bag, ages, links, lines
vars == <<row, line, bag, ages, links, lines>>

TypeOK ==
    /\ row \in (0..2) \X (0..2) \X (0..2)
    /\ Len(line) <= 3 /\ line \in Seq(0..2)
    /\ bag \in SUBSET (0..2)
    /\ ages \in [1..2 -> 0..2]
    /\ links \in SUBSET ((0..2) \X (0..2))
    /\ (\A x \in lines: Len(x) <= 2 /\ x \in Seq(0..1))

Init ==
    /\ row = <<1, 2, 0>>
    /\ line = <<1, 2>>
    /\ bag = {1}
    /\ ages = (2 :> 1) @@ (1 :> 0)
    /\ links = {<<0, 1>>, <<1, 2>>}
    /\ lines = {<<0, 1>>}

Go ==
    /\ bag' = {0, 1}
    /\ UNCHANGED <<row, line, ages, links, lines>>

Next ==
    \/ Go

Spec == Init /\ [][Next]_vars

\* keys
keys == Cardinality(DOMAIN ages) = 2

\* no keys
no_keys == Cardinality({}) = 0

\* rest
rest == Tail(line) = <<2>>

\* subsets
subsets == Cardinality(SUBSET bag) <= 4

\* steps
steps == Cardinality(Closure(links)) = 3

\* no steps
no_steps == Cardinality(Closure({})) = 0

\* row
row_2 == Len(row) = 3

\* Left out: "a set has no keys": it is not clear what kind of collection this is.

\* Left out: "nor a list": it is not clear what kind of collection this is.

\* Left out: "a tuple has no rest": it is not clear what kind of collection this is.

\* Left out: "nor a map": it is not clear what kind of collection this is.

\* Left out: "a list has no subsets": it is not clear what kind of collection this is.

\* Left out: "lists are not pairs": it is not clear what kind of collection this is.

\* Left out: "nor is a tuple a set of them": it is not clear what kind of collection this is.

\* Left out: "a list never expires": a number is needed here.
==============================================================

---- left_out_kinds.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT keys
INVARIANT no_keys
INVARIANT rest
INVARIANT subsets
INVARIANT steps
INVARIANT no_steps
INVARIANT row_2

---- left out: a set has no keys: it is not clear what kind of collection this is

---- left out: nor a list: it is not clear what kind of collection this is

---- left out: a tuple has no rest: it is not clear what kind of collection this is

---- left out: nor a map: it is not clear what kind of collection this is

---- left out: a list has no subsets: it is not clear what kind of collection this is

---- left out: lists are not pairs: it is not clear what kind of collection this is

---- left out: nor is a tuple a set of them: it is not clear what kind of collection this is

---- left out: a list never expires: a number is needed here
