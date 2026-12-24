-------------------- MODULE copy_in_map --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

C == {1, 2}

VARIABLES m, some_keys, seen
vars == <<m, some_keys, seen>>

TypeOK ==
    /\ m \in [{1, 2} -> 0..1]
    /\ some_keys \in SUBSET {1, 2}
    /\ seen \in [C -> BOOLEAN]

Init ==
    /\ m = (2 :> 0) @@ (1 :> 0)
    /\ some_keys = {1}
    /\ seen = [self \in C |-> FALSE]

More ==
    /\ some_keys' = {1, 2}
    /\ UNCHANGED <<m, seen>>

Look(self) ==
    /\ self \in DOMAIN m /\ self \notin DOMAIN [k \in some_keys |-> 1]
    /\ seen' = [seen EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<m, some_keys>>

Next ==
    \/ More
    \/ \E self \in C: Look(self)

Spec == Init /\ [][Next]_vars

\* a key
a_key == \A c \in C: c \in DOMAIN m

\* not every key
not_every_key == \A c \in C: c \in DOMAIN ((1 :> 0))

\* seen
\* Possible if TLC finds this violated.
seen_2 == TypeOK => ~seen[2]

\* the first looks
the_first_looks == ~seen[1]
===========================================================

---- copy_in_map.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a_key
INVARIANT not_every_key
INVARIANT the_first_looks

---- copy_in_map_seen_2.cfg: seen
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT seen_2
