-------------------- MODULE pattern_two_actors --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Clerk == {"ana", "ben"}
Boss == {"ana", "ben"}

VARIABLES g, Clerk_z, Boss_z, c0, c1, seen
vars == <<g, Clerk_z, Boss_z, c0, c1, seen>>

TypeOK ==
    /\ g \in 0..2
    /\ Clerk_z \in [Clerk -> 0..1]
    /\ Boss_z \in [Boss -> 0..1]
    /\ Len(c0) <= 1 /\ c0 \in Seq(Clerk)
    /\ Len(c1) <= 1 /\ c1 \in Seq(Boss)
    /\ seen \in 0..2

Init ==
    /\ g = 0
    /\ Clerk_z = [self \in Clerk |-> 0]
    /\ Boss_z = [self \in Boss |-> 0]
    /\ c0 = <<>>
    /\ c1 = <<>>
    /\ seen = 0

Go ==
    /\ g = 0
    /\ Len(c1) < 1
    /\ Len(c0) < 1
    /\ g' = 1
    /\ c0' = Append(c0, "ben")
    /\ c1' = Append(c1, "ana")
    /\ UNCHANGED <<Clerk_z, Boss_z, seen>>

On__ ==
    /\ c0 # <<>>
    /\ LET msg == Head(c0)
       IN  /\ TRUE
           /\ LET event == [kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "c0", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "S" /\ event.id = 1 /\ event.channel \in {"c0"} /\ event.msg = "ana"
              IN  /\ c0' = Tail(c0)
                  /\ seen' = (IF test THEN 1 ELSE seen)
                  /\ UNCHANGED <<g, Clerk_z, Boss_z, c1>>

S_On__ ==
    /\ c1 # <<>>
    /\ LET msg == Head(c1)
       IN  /\ TRUE
           /\ LET event == [kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "c1", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "S" /\ event.id = 1 /\ event.channel \in {"c0"} /\ event.msg = "ana"
              IN  /\ c1' = Tail(c1)
                  /\ seen' = (IF test THEN 1 ELSE seen)
                  /\ UNCHANGED <<g, Clerk_z, Boss_z, c0>>

Next ==
    \/ Go
    \/ On__
    \/ S_On__

Spec == Init /\ [][Next]_vars

\* m: a clerk
m_a_clerk == seen = 0
==================================================================

---- pattern_two_actors.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT m_a_clerk
