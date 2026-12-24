-------------------- MODULE loop_optional --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == 1..2

VARIABLES v, peers
vars == <<v, peers>>

TypeOK ==
    /\ v \in [A -> 0..2]
    /\ peers \in [A -> SUBSET (A \cup {none})]

Init ==
    /\ v = [self \in A |-> 0]
    /\ peers = [self \in A |-> {none}]

T(self) ==
    /\ \E p \in A:
         /\ (none \in peers[self] \cup {p} => (none # none => Assert(none # none, "there is no copy here")))
         /\ LET new_v == ([v EXCEPT ![none] = IF none \in peers[self] \cup {p} THEN IF none # none THEN (v[none] + 1) % 3 ELSE v[none] ELSE v[none]][1] + 1) % 3
                new_v_1 == [v EXCEPT ![none] = IF none \in peers[self] \cup {p} THEN IF none # none THEN (v[none] + 1) % 3 ELSE v[none] ELSE v[none], ![1] = IF 1 \in peers[self] \cup {p} THEN IF 1 # none THEN new_v ELSE [v EXCEPT ![none] = IF none \in peers[self] \cup {p} THEN IF none # none THEN (v[none] + 1) % 3 ELSE v[none] ELSE v[none]][1] ELSE [v EXCEPT ![none] = IF none \in peers[self] \cup {p} THEN IF none # none THEN (v[none] + 1) % 3 ELSE v[none] ELSE v[none]][1]]
                new_v_2 == [v EXCEPT ![none] = IF none \in peers[self] \cup {p} THEN IF none # none THEN (v[none] + 1) % 3 ELSE v[none] ELSE v[none], ![1] = IF 1 \in peers[self] \cup {p} THEN IF 1 # none THEN new_v ELSE [v EXCEPT ![none] = IF none \in peers[self] \cup {p} THEN IF none # none THEN (v[none] + 1) % 3 ELSE v[none] ELSE v[none]][1] ELSE [v EXCEPT ![none] = IF none \in peers[self] \cup {p} THEN IF none # none THEN (v[none] + 1) % 3 ELSE v[none] ELSE v[none]][1]]
            IN  /\ (1 \in peers[self] \cup {p} => (1 # none => Assert(1 # none, "there is no copy here")))
                /\ (2 \in peers[self] \cup {p} => (2 # none => Assert(2 # none, "there is no copy here")))
                /\ v' = [new_v_2 EXCEPT ![2] = IF 2 \in peers[self] \cup {p} THEN IF 2 # none THEN (new_v_2[2] + 1) % 3 ELSE new_v_2[2] ELSE new_v_2[2]]
                /\ peers' = [peers EXCEPT ![self] = peers[self] \cup {p}]

Next ==
    \/ \E self \in A: T(self)

Spec == Init /\ [][Next]_vars

\* p
\* Possible if TLC finds this violated.
p_2 == TypeOK => ~(v[1] = 2)
=============================================================

---- loop_optional.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- loop_optional_p_2.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p_2
