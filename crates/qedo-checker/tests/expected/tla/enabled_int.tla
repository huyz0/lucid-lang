-------------------- MODULE enabled_int --------------------
\* Enabled past the bound
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, p, small, sent, pc, points, wire
vars == <<x, p, small, sent, pc, points, wire>>

Can_Up ==
    TRUE
Can_Move ==
    TRUE
Sends_Sender_start(Fits(_)) ==
    /\ pc = "start"
    /\ ~sent
    /\ Len(wire) < 1
    /\ Fits([kind |-> "send", actor |-> "Sender", id |-> 1, channel |-> "wire", msg |-> x + 1])
Can_Pointer_point ==
    /\ Len(points) < 1
Sends_Pointer_point(Fits(_)) ==
    /\ Len(points) < 1
    /\ Fits([kind |-> "send", actor |-> "Pointer", id |-> 1, channel |-> "points", msg |-> [x |-> x + 1]])
Can_Sender_more ==
    /\ pc = "more"
Can_Small ==
    /\ (small + x) \in 0..1

TypeOK ==
    /\ x \in Int
    /\ p \in [x: Int]
    /\ small \in 0..1
    /\ sent \in BOOLEAN
    /\ Len(points) <= 1 /\ points \in Seq([x: Int])
    /\ Len(wire) <= 1 /\ wire \in Seq(Int)

Init ==
    /\ x = 0
    /\ p = [x |-> 0]
    /\ small = 0
    /\ sent = FALSE
    /\ pc = "start"
    /\ points = <<>>
    /\ wire = <<>>

Up ==
    /\ IF (x + 1) \in -1..2
       THEN /\ x' = x + 1
            /\ UNCHANGED <<p, small, sent, pc, points, wire>>
       ELSE UNCHANGED vars

Move ==
    /\ IF [x |-> x + 1] \in [x: -1..2]
       THEN /\ p' = [x |-> x + 1]
            /\ UNCHANGED <<x, small, sent, pc, points, wire>>
       ELSE UNCHANGED vars

Small ==
    /\ small' = small + x
    /\ UNCHANGED <<x, p, sent, pc, points, wire>>

point ==
    /\ IF [x |-> x + 1] \in [x: -1..2]
       THEN /\ Len(points) < 1
            /\ points' = Append(points, [x |-> x + 1])
            /\ UNCHANGED <<x, p, small, sent, pc, wire>>
       ELSE UNCHANGED vars

On__ ==
    /\ points # <<>>
    /\ LET msg == Head(points)
       IN  /\ small' = small
           /\ points' = Tail(points)
           /\ UNCHANGED <<x, p, sent, pc, wire>>

Sender_start ==
    /\ pc = "start"
    /\ ~sent
    /\ IF (x + 1) \in -1..2
       THEN /\ Len(wire) < 1
            /\ sent' = TRUE
            /\ pc' = "more"
            /\ wire' = Append(wire, x + 1)
            /\ UNCHANGED <<x, p, small, points>>
       ELSE UNCHANGED vars

Sender_more ==
    /\ pc = "more"
    /\ IF (x + 1) \in -1..2
       THEN /\ x' = x + 1
            /\ pc' = "start"
            /\ UNCHANGED <<p, small, sent, points, wire>>
       ELSE UNCHANGED vars

Sender_process ==
    \/ Sender_start
    \/ Sender_more

Reader_On__ ==
    /\ wire # <<>>
    /\ LET msg == Head(wire)
       IN  /\ sent' = FALSE
           /\ wire' = Tail(wire)
           /\ UNCHANGED <<x, p, small, pc, points>>

Next ==
    \/ Up
    \/ Move
    \/ Small
    \/ point
    \/ On__
    \/ Sender_process
    \/ Reader_On__

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* up
up == Can_Up

\* a field
a_field == Can_Move

\* a message
a_message == (pc = "start" /\ ~sent) => Sends_Sender_start(LAMBDA e: e.kind = "send" /\ e.actor = "Sender" /\ e.id = 1)

\* a message with a field
a_message_with_a_field == Can_Pointer_point => Sends_Pointer_point(LAMBDA e: e.kind = "send" /\ e.actor = "Pointer" /\ e.id = 1 /\ [x |-> x + 1] = [x |-> x + 1] /\ e.channel \in {"points"} /\ e.msg = [x |-> x + 1])

\* a process
a_process == pc = "more" => Can_Sender_more

\* an error is not a step
an_error_is_not_a_step == Can_Small = (small + x \in 0..1)
===========================================================

---- enabled_int.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT up
INVARIANT a_field
INVARIANT a_message
INVARIANT a_message_with_a_field
INVARIANT a_process
INVARIANT an_error_is_not_a_step
