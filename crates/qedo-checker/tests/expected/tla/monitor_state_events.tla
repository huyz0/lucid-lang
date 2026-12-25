-------------------- MODULE monitor_state_events --------------------
\* Monitor state events
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES x, net, seen, n
vars == <<x, net, seen, n>>

TypeOK ==
    /\ x \in 0..2
    /\ Len(net) <= 2 /\ net \in Seq({"Ping", "Pong"})
    /\ seen \in 0..1
    /\ n \in 0..4

Init ==
    /\ x = 0
    /\ net = <<>>
    /\ seen = 0
    /\ n = 0

Up ==
    /\ x < 2
    /\ Assert((x + 1) \in 0..2, "x would leave its type")
    /\ Len(net) < 2
    /\ LET test == x + 1 = 2 /\ x = 1 /\ (\E e \in Elems(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Up"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "net", msg |-> "Ping"]>>): e.kind = "step" /\ e.name = "Up" /\ e.actor = none)
       IN  /\ x' = x + 1
           /\ net' = Append(net, "Ping")
           /\ seen' = (IF test THEN 1 ELSE seen)
           /\ n' = (IF x + 1 > 0 THEN n + 1 ELSE n)

Next ==
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == x = 2
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* rises: the handler ran
rises_the_handler_ran == seen = 0

\* once a step: a condition handler runs once a step
once_a_step_a_condition_handler_runs_once_a_step == n <= 2
====================================================================

---- monitor_state_events.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT rises_the_handler_ran
INVARIANT once_a_step_a_condition_handler_runs_once_a_step
