-------------------- MODULE possible_before --------------------
\* Possible before
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Node == 1..2
Guest == {1}

VARIABLES n, spot, left, seen, rest, room, Guest_pc, alive, Idle_pc, post, loop, i, Idle_loop, Idle_i, last, was_n, was_spot, was_left, was_seen, was_rest, was_room, was_Guest_pc, was_alive, was_Idle_pc, was_post, was_loop, was_i, was_Idle_loop, was_Idle_i
vars == <<n, spot, left, seen, rest, room, Guest_pc, alive, Idle_pc, post, loop, i, Idle_loop, Idle_i, last, was_n, was_spot, was_left, was_seen, was_rest, was_room, was_Guest_pc, was_alive, was_Idle_pc, was_post, was_loop, was_i, was_Idle_loop, was_Idle_i>>

Was_Can_Node_Look(self) ==
    /\ (was_rest[self] = none \/ was_rest[self] = 0) = TRUE
Was_Sends_Node_Post(self, Fits(_)) ==
    /\ Len(was_post[1]) < 1
    /\ Fits([kind |-> "send", actor |-> "Node", id |-> self, channel |-> "post", msg |-> was_left[self]])
Was_Can_Move ==
    /\ was_spot.x < 1
    /\ (was_spot.x + 1) \in 0..1
Was_Can_Mark ==
    /\ \E c \in Node:
         /\ was_seen[c] = was_spot.x
Was_Can_Let ==
    /\ (\E c \in Guest: ~was_alive[c]) = TRUE
Can_Let ==
    /\ (\E c \in Guest: ~alive[c]) = TRUE
Was_Can_Guest_wake(self) ==
    /\ was_alive[self]
    /\ was_Guest_pc[self] = "wake"
    /\ was_room[self] = was_i[self]
    /\ IF was_loop[self] = <<>>
       THEN TRUE
       ELSE /\ was_n # Head(was_loop[self])

TypeOK ==
    /\ n \in 0..1
    /\ spot \in [x: 0..1, at: 0..1]
    /\ left \in [Node -> 0..1]
    /\ seen \in [Node -> 0..1]
    /\ rest \in [Node -> (0..1) \cup {none}]
    /\ room \in [Guest -> 0..1]
    /\ alive \in [Guest -> BOOLEAN]
    /\ \A c \in Node: Len(post[c]) <= 1 /\ post[c] \in Seq(0..1)

Init ==
    /\ n = 0
    /\ spot = [x |-> 0, at |-> 0]
    /\ left = [x \in Node |-> 1]
    /\ seen = [self \in Node |-> 0]
    /\ rest = [self \in Node |-> none]
    /\ room = [self \in Guest |-> 0]
    /\ Guest_pc = [self \in Guest |-> "start"]
    /\ alive = [self \in Guest |-> FALSE]
    /\ Idle_pc = "start"
    /\ post = [self \in Node |-> <<>>]
    /\ loop = [self \in Guest |-> none]
    /\ i = [self \in Guest |-> none]
    /\ Idle_loop = none
    /\ Idle_i = none
    /\ last = [events |-> <<>>]
    /\ was_n = n
    /\ was_spot = spot
    /\ was_left = left
    /\ was_seen = seen
    /\ was_rest = rest
    /\ was_room = room
    /\ was_Guest_pc = Guest_pc
    /\ was_alive = alive
    /\ was_Idle_pc = Idle_pc
    /\ was_post = post
    /\ was_loop = loop
    /\ was_i = i
    /\ was_Idle_loop = Idle_loop
    /\ was_Idle_i = Idle_i

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ was_n' = n
    /\ was_spot' = spot
    /\ was_left' = left
    /\ was_seen' = seen
    /\ was_rest' = rest
    /\ was_room' = room
    /\ was_Guest_pc' = Guest_pc
    /\ was_alive' = alive
    /\ was_Idle_pc' = Idle_pc
    /\ was_post' = post
    /\ was_loop' = loop
    /\ was_i' = i
    /\ was_Idle_loop' = Idle_loop
    /\ was_Idle_i' = Idle_i

Move ==
    /\ spot.x < 1
    /\ n' = [spot EXCEPT !.x = spot.x + 1].x
    /\ spot' = [spot EXCEPT !.x = spot.x + 1]
    /\ UNCHANGED <<left, seen, rest, room, Guest_pc, alive, Idle_pc, post, loop, i, Idle_loop, Idle_i>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Move"]>>, FALSE)

Mark ==
    /\ \E c \in Node:
         /\ seen[c] = spot.x
         /\ seen' = [seen EXCEPT ![c] = 0]
         /\ UNCHANGED <<n, spot, left, rest, room, Guest_pc, alive, Idle_pc, post, loop, i, Idle_loop, Idle_i>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Mark"]>>, FALSE)

Let ==
    /\ (\E c \in Guest: ~alive[c]) = TRUE
    /\ LET new == Min({c \in Guest: ~alive[c]})
       IN  /\ room' = [room EXCEPT ![new] = spot.at]
           /\ alive' = [alive EXCEPT ![new] = TRUE]
           /\ UNCHANGED <<n, spot, left, seen, rest, Guest_pc, Idle_pc, post, loop, i, Idle_loop, Idle_i>>
           /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Let"]>>, FALSE)

Look(self) ==
    /\ (rest[self] = none \/ rest[self] = 0) = TRUE
    /\ seen' = [seen EXCEPT ![self] = 1 - (seen[self] * 1)]
    /\ rest' = [rest EXCEPT ![self] = 1]
    /\ UNCHANGED <<n, spot, left, room, Guest_pc, alive, Idle_pc, post, loop, i, Idle_loop, Idle_i>>
    /\ Record(<<[kind |-> "step", actor |-> "Node", id |-> self, name |-> "Look"]>>, FALSE)

Post(self) ==
    /\ Len(post[1]) < 1
    /\ left' = [left EXCEPT ![self] = 0]
    /\ post' = [post EXCEPT ![1] = Append(post[1], left[self])]
    /\ UNCHANGED <<n, spot, seen, rest, room, Guest_pc, alive, Idle_pc, loop, i, Idle_loop, Idle_i>>
    /\ Record(<<[kind |-> "step", actor |-> "Node", id |-> self, name |-> "Post"], [kind |-> "send", actor |-> "Node", id |-> self, channel |-> "post", msg |-> left[self]]>>, FALSE)

On_k(self) ==
    /\ post[self] # <<>>
    /\ LET msg == Head(post[self])
       IN  /\ msg = n
           /\ n' = 1 - msg
           /\ post' = [post EXCEPT ![self] = Tail(post[self])]
           /\ UNCHANGED <<spot, left, seen, rest, room, Guest_pc, alive, Idle_pc, loop, i, Idle_loop, Idle_i>>
           /\ Record(<<[kind |-> "receive", actor |-> "Node", id |-> self, channel |-> "post", msg |-> msg]>>, FALSE)

Guest_start(self) ==
    /\ alive[self]
    /\ Guest_pc[self] = "start"
    /\ n > 0
    /\ Guest_pc' = [Guest_pc EXCEPT ![self] = "sleep"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ i' = [i EXCEPT ![self] = none]
    /\ UNCHANGED <<n, spot, left, seen, rest, room, alive, Idle_pc, post, Idle_loop, Idle_i>>
    /\ Record(<<[kind |-> "step", actor |-> "Guest", id |-> self, name |-> "start"]>>, FALSE)

Guest_sleep(self) ==
    /\ alive[self]
    /\ Guest_pc[self] = "sleep"
    /\ n # 0
    /\ n' = 0
    /\ Guest_pc' = [Guest_pc EXCEPT ![self] = "wake"]
    /\ loop' = [loop EXCEPT ![self] = <<1>>]
    /\ i' = [i EXCEPT ![self] = 0]
    /\ UNCHANGED <<spot, left, seen, rest, room, alive, Idle_pc, post, Idle_loop, Idle_i>>
    /\ Record(<<[kind |-> "step", actor |-> "Guest", id |-> self, name |-> "sleep"]>>, FALSE)

Guest_wake(self) ==
    /\ alive[self]
    /\ Guest_pc[self] = "wake"
    /\ room[self] = i[self]
    /\ IF loop[self] = <<>>
       THEN /\ room' = [room EXCEPT ![self] = 0]
            /\ Guest_pc' = [Guest_pc EXCEPT ![self] = "start"]
            /\ alive' = [alive EXCEPT ![self] = FALSE]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ i' = [i EXCEPT ![self] = none]
            /\ UNCHANGED <<n, spot, left, seen, rest, Idle_pc, post, Idle_loop, Idle_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Guest", id |-> self, name |-> "wake"]>>, FALSE)
       ELSE /\ n # Head(loop[self])
            /\ n' = Head(loop[self])
            /\ room' = [room EXCEPT ![self] = 1 - i[self]]
            /\ Guest_pc' = [Guest_pc EXCEPT ![self] = "wake"]
            /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
            /\ i' = [i EXCEPT ![self] = Head(loop[self])]
            /\ UNCHANGED <<spot, left, seen, rest, alive, Idle_pc, post, Idle_loop, Idle_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Guest", id |-> self, name |-> "wake"]>>, FALSE)

Guest_process(self) ==
    \/ Guest_start(self)
    \/ Guest_sleep(self)
    \/ Guest_wake(self)

Idle_start ==
    /\ Idle_pc = "start"
    /\ Idle_pc' = "Done"
    /\ Idle_loop' = none
    /\ Idle_i' = none
    /\ UNCHANGED <<n, spot, left, seen, rest, room, Guest_pc, alive, post, loop, i>>
    /\ Record(<<[kind |-> "step", actor |-> "Idle", id |-> 1, name |-> "start"]>>, FALSE)

Idle_process ==
    \/ Idle_start

Tick ==
    /\ (\E c \in Node: (rest[c] # none /\ rest[c] > 0))
    /\ rest' = [c \in Node |-> IF (rest[c] # none /\ rest[c] > 0) THEN rest[c] - 1 ELSE rest[c]]
    /\ UNCHANGED <<n, spot, left, seen, room, Guest_pc, alive, Idle_pc, post, loop, i, Idle_loop, Idle_i>>
    /\ Record(<<>>, FALSE)

Next ==
    \/ Move
    \/ Mark
    \/ Let
    \/ \E self \in Node: Look(self)
    \/ \E self \in Node: Post(self)
    \/ \E self \in Node: On_k(self)
    \/ \E self \in Guest: Guest_process(self)
    \/ Idle_process
    \/ Tick

Spec == Init /\ [][Next]_vars

\* a timer
a_timer == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Look" /\ e.actor = "Node" /\ e.id = 1) => Was_Can_Node_Look(1)

\* a queue
a_queue == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Post" /\ e.actor = "Node" /\ e.id = 2) => Was_Sends_Node_Post(2, LAMBDA e: e.kind = "send" /\ e.actor = "Node" /\ e.id = 2)

\* a field
a_field == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Move" /\ e.actor = none) => (Was_Can_Move /\ n \in 0..2)

\* a copy
a_copy == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Mark" /\ e.actor = none) => Was_Can_Mark

\* a pool
a_pool == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Let" /\ e.actor = none) => (Was_Can_Let /\ ~Can_Let)

\* a loop
a_loop == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "wake" /\ e.actor = "Guest" /\ e.id = 1) => Was_Can_Guest_wake(1)

\* nowhere
nowhere == ~FALSE /\ ~FALSE
===============================================================

---- possible_before.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT a_timer
INVARIANT a_queue
INVARIANT a_field
INVARIANT a_copy
INVARIANT a_pool
INVARIANT a_loop
INVARIANT nowhere
