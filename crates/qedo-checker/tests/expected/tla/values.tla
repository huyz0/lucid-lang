-------------------- MODULE values --------------------
\* Values
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Person == {"ana", "ben"}

VARIABLES e, m, msg, x, said, pc
vars == <<e, m, msg, x, said, pc>>

TypeOK ==
    /\ e \in SUBSET (0..2)
    /\ m \in [0..1 -> 0..1]
    /\ msg \in [type: {"Data"}, n: 0..1] \cup [type: {"Ping"}]
    /\ x \in 0..1
    /\ said \in [Person -> 0..1]

Init ==
    /\ e = {}
    /\ m = (1 :> 0) @@ (0 :> 1)
    /\ msg = [type |-> "Data", n |-> 1]
    /\ x = 0
    /\ said = [self \in Person |-> 0]
    /\ pc = "start"

P_start ==
    /\ pc = "start"
    /\ IF x = 0
       THEN /\ pc' = "inside"
            /\ UNCHANGED <<e, m, msg, x, said>>
       ELSE /\ pc' = "Done"
            /\ UNCHANGED <<e, m, msg, x, said>>

P_inside ==
    /\ pc = "inside"
    /\ x' = 1
    /\ pc' = "Done"
    /\ UNCHANGED <<e, m, msg, said>>

P_process ==
    \/ P_start
    \/ P_inside

Next ==
    \/ P_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* copies are members
copies_are_members == "ana" \in {"ana", "ben"}

\* empty is empty
empty_is_empty == e = {} /\ {} = e /\ e \ {} = e

\* a full map is not empty
a_full_map_is_not_empty == ~(e = {} /\ DOMAIN m = {})

\* variant field
variant_field == msg.n = 1

\* step in an if
\* Possible if TLC finds this violated.
step_in_an_if == TypeOK => ~(pc = "inside")

\* map with a filter
map_with_a_filter == [k \in {k \in {0, 1}: k = 1} |-> 1] = (1 :> 1)

\* Left out: "an empty map is the empty set": this mixes different kinds of values, which TLA+ tools cannot compare.
======================================================

---- values.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT copies_are_members
INVARIANT empty_is_empty
INVARIANT a_full_map_is_not_empty
INVARIANT variant_field
INVARIANT map_with_a_filter

---- values_step_in_an_if.cfg: step in an if
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT step_in_an_if

---- left out: an empty map is the empty set: this mixes different kinds of values, which TLA+ tools cannot compare
