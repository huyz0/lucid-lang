-------------------- MODULE mixed_c22 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
pc == 1..2

VARIABLES x, alive, v, pc_pc, matched
vars == <<x, alive, v, pc_pc, matched>>

TypeOK ==
    /\ x \in 0..3
    /\ alive \in [pc -> 0..1]
    /\ v \in [pc -> 0..1]

Init ==
    /\ x = 0
    /\ alive = [self \in pc |-> 0]
    /\ v = [self \in pc |-> 0]
    /\ pc_pc = [self \in pc |-> "start"]
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Done" /\ e.actor = "pc" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "start" /\ e.actor = "pc" /\ e.id = 1) THEN {2} ELSE {}) \cup (IF 2 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Done" /\ e.actor = "pc" /\ e.id = 1) THEN {3} ELSE {}) \cup (matched \cap {2})

pc_start(self) ==
    /\ pc_pc[self] = "start"
    /\ pc_pc' = [pc_pc EXCEPT ![self] = "Done 2"]
    /\ UNCHANGED <<x, alive, v>>
    /\ Record(<<[kind |-> "step", actor |-> "pc", id |-> self, name |-> "start"]>>, FALSE)

pc_Done_2(self) ==
    /\ pc_pc[self] = "Done 2"
    /\ v' = [v EXCEPT ![self] = 1]
    /\ pc_pc' = [pc_pc EXCEPT ![self] = "start 2"]
    /\ UNCHANGED <<x, alive>>
    /\ Record(<<[kind |-> "step", actor |-> "pc", id |-> self, name |-> "Done"]>>, FALSE)

pc_start_2(self) ==
    /\ pc_pc[self] = "start 2"
    /\ alive' = [alive EXCEPT ![self] = 1]
    /\ pc_pc' = [pc_pc EXCEPT ![self] = "Done 3"]
    /\ UNCHANGED <<x, v>>
    /\ Record(<<[kind |-> "step", actor |-> "pc", id |-> self, name |-> "start"]>>, FALSE)

pc_Done_3(self) ==
    /\ pc_pc[self] = "Done 3"
    /\ v' = [v EXCEPT ![self] = 0]
    /\ pc_pc' = [pc_pc EXCEPT ![self] = "self"]
    /\ UNCHANGED <<x, alive>>
    /\ Record(<<[kind |-> "step", actor |-> "pc", id |-> self, name |-> "Done"]>>, FALSE)

pc_self(self) ==
    /\ pc_pc[self] = "self"
    /\ x' = 1
    /\ pc_pc' = [pc_pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<alive, v>>
    /\ Record(<<[kind |-> "step", actor |-> "pc", id |-> self, name |-> "self"]>>, FALSE)

pc_process(self) ==
    \/ pc_start(self)
    \/ pc_Done_2(self)
    \/ pc_start_2(self)
    \/ pc_Done_3(self)
    \/ pc_self(self)

Next ==
    \/ \E self \in pc: pc_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in pc: pc_pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Fairness ==
    /\ \A self \in pc: WF_vars(pc_process(self))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* a
\* Possible if TLC finds this violated.
a == TypeOK => ~(pc_pc[1] \in {"Done 2", "Done 3"})

\* b
\* Possible if TLC finds this violated.
b == TypeOK => ~(pc_pc[1] = "Done" /\ pc_pc[2] \in {"start 2", "start"})

\* c
c_2 == pc_pc[1] \in {"start 2", "start"} => v[1] <= 1

\* d
\* Possible if TLC finds this violated.
d == TypeOK => ~(alive[1] = 1)

\* scenario: s
\* Possible if TLC finds this violated.
scenario_s == TypeOK => 3 \notin matched

\* e
e_2 == <>(pc_pc[1] = "Done")
=========================================================

---- mixed_c22.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT c_2
PROPERTY e_2

---- mixed_c22_a.cfg: a
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a

---- mixed_c22_b.cfg: b
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT b

---- mixed_c22_d.cfg: d
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT d

---- mixed_c22_scenario_s.cfg: scenario: s
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_s
