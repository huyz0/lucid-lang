-------------------- MODULE places_of_records --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES n, l, m, s, o, g, gs
vars == <<n, l, m, s, o, g, gs>>

TypeOK ==
    /\ n \in 0..3
    /\ Len(l) <= 2 /\ l \in Seq([f: 0..2])
    /\ m \in [{"red", "green"} -> [f: 0..2]]
    /\ s \in SUBSET [f: 0..2]
    /\ o \in [f: 0..2] \cup {none}
    /\ g \in [type: {"Data"}, f: 0..2] \cup [type: {"Stop"}]
    /\ Len(gs) <= 1 /\ gs \in Seq([type: {"Data"}, f: 0..2] \cup [type: {"Stop"}])

Init ==
    /\ n = 0
    /\ l = <<>>
    /\ m = ("green" :> [f |-> 0]) @@ ("red" :> [f |-> 0])
    /\ s = {}
    /\ o = none
    /\ g = [type |-> "Stop"]
    /\ gs = <<>>

Up ==
    /\ n' = Min({n + 1, 3})
    /\ UNCHANGED <<l, m, s, o, g, gs>>

All ==
    /\ l' = <<[f |-> n], [f |-> n]>>
    /\ m' = ("green" :> [f |-> 1]) @@ ("red" :> [f |-> n])
    /\ s' = {[f |-> n], [f |-> 0]}
    /\ o' = [f |-> n]
    /\ g' = [type |-> "Data", f |-> n]
    /\ gs' = <<[type |-> "Data", f |-> n]>>
    /\ UNCHANGED n

Look ==
    /\ o # [f |-> (IF n \in 0..2 THEN n ELSE Assert(FALSE, "f would leave its type"))] /\ g # [type |-> "Data", f |-> 2] /\ l # <<[f |-> (IF n \in 0..2 THEN n ELSE Assert(FALSE, "f would leave its type"))]>>
    /\ [type |-> "Data", f |-> (IF n \in 0..2 THEN n ELSE Assert(FALSE, "f would leave its type"))] \notin {g} /\ <<>> = <<>>
    /\ n' = 0
    /\ UNCHANGED <<l, m, s, o, g, gs>>

Next ==
    \/ Up
    \/ All
    \/ Look

Spec == Init /\ [][Next]_vars

\* len
len == Len(l) <= 2
=================================================================

---- places_of_records.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT len
