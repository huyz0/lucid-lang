-------------------- MODULE copies_in_places --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
P == 1..2

VARIABLES h, l, m, pair, both, x, next
vars == <<h, l, m, pair, both, x, next>>

TypeOK ==
    /\ h \in P \cup {none}
    /\ Len(l) <= 1 /\ l \in Seq(P)
    /\ m \in [0..1 -> P]
    /\ pair \in [left: P, right: P \cup {none}]
    /\ both \in P \X (0..1)
    /\ x \in [P -> 0..2]
    /\ next \in [P -> P \cup {none}]

Init ==
    /\ h = none
    /\ l = <<2>>
    /\ m = (1 :> 2) @@ (0 :> 1)
    /\ pair = [left |-> 1, right |-> none]
    /\ both = <<2, 0>>
    /\ x = [self \in P |-> 0]
    /\ next = [self \in P |-> none]

Take ==
    /\ h = none
    /\ h' = 1
    /\ UNCHANGED <<l, m, pair, both, x, next>>

Through ==
    /\ h # none
    /\ Assert(h # none, "there is no copy here")
    /\ Assert(h # none, "there is no copy here")
    /\ Assert(2 # none, "there is no copy here")
    /\ h' = none
    /\ x' = [x EXCEPT ![h] = 1, ![2] = 2]
    /\ next' = [next EXCEPT ![h] = 2]
    /\ UNCHANGED <<l, m, pair, both>>

List ==
    /\ x' = [x EXCEPT ![l[1]] = 1 - Min({x[l[1]], 1})]
    /\ UNCHANGED <<h, l, m, pair, both, next>>

Map ==
    /\ x' = [x EXCEPT ![m[0]] = x[m[0]] + (IF x[m[0]] < 2 THEN 1 ELSE 0)]
    /\ UNCHANGED <<h, l, m, pair, both, next>>

Field ==
    /\ pair.right = none
    /\ Assert([pair EXCEPT !.right = 2].right # none, "there is no copy here")
    /\ pair' = [pair EXCEPT !.right = 2]
    /\ x' = [x EXCEPT ![pair.left] = 0, ![[pair EXCEPT !.right = 2].right] = 2]
    /\ UNCHANGED <<h, l, m, both, next>>

Tuple ==
    /\ x' = [x EXCEPT ![both[1]] = both[2]]
    /\ UNCHANGED <<h, l, m, pair, both, next>>

Next ==
    \/ Take
    \/ Through
    \/ List
    \/ Map
    \/ Field
    \/ Tuple

Spec == Init /\ [][Next]_vars

\* both change
\* Possible if TLC finds this violated.
both_change == TypeOK => ~(x[1] = 1 /\ x[2] = 2)

\* the first counts
\* Possible if TLC finds this violated.
the_first_counts == TypeOK => ~(x[1] = 2)
================================================================

---- copies_in_places.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- copies_in_places_both_change.cfg: both change
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both_change

---- copies_in_places_the_first_counts.cfg: the first counts
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT the_first_counts
