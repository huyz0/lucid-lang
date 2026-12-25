-------------------- MODULE place_chosen --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES last_2, n, m, l
vars == <<last_2, n, m, l>>

TypeOK ==
    /\ last_2 \in {"red", "green"} \cup {none}
    /\ n \in 0..2
    /\ m \in [{"red", "green"} -> {"red", "green"}]
    /\ Len(l) <= 2 /\ l \in Seq(0..2)

Init ==
    /\ last_2 = none
    /\ n = 0
    /\ m = ("green" :> "red") @@ ("red" :> "green")
    /\ l = <<0, 1>>

Paint ==
    /\ Assert((IF last_2 # none THEN last_2 ELSE "red") \in DOMAIN m, "m has no such place")
    /\ last_2' = "green"
    /\ m' = [m EXCEPT ![IF last_2 # none THEN last_2 ELSE "red"] = "red"]
    /\ UNCHANGED <<n, l>>

List ==
    /\ Assert((IF last_2 = none THEN n ELSE 0) + 1 \in DOMAIN l, "l has no such place")
    /\ n' = Min({n + 1, 1})
    /\ l' = [l EXCEPT ![(IF last_2 = none THEN n ELSE 0) + 1] = 2]
    /\ UNCHANGED <<last_2, m>>

Back ==
    /\ last_2' = none
    /\ UNCHANGED <<n, m, l>>

Next ==
    \/ Paint
    \/ List
    \/ Back

Spec == Init /\ [][Next]_vars

\* red
\* Possible if TLC finds this violated.
red == TypeOK => ~(m["green"] = "red" /\ m["red"] = "red")
============================================================

---- place_chosen.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- place_chosen_red.cfg: red
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT red
