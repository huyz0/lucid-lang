-------------------- MODULE pattern_field_order --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == {1}
B == 1..2

VARIABLES g, ks, fr, seen, mk, opt, steps, A_v, B_v, S_v, pc, c0, mc, ms, matched
vars == <<g, ks, fr, seen, mk, opt, steps, A_v, B_v, S_v, pc, c0, mc, ms, matched>>

TypeOK ==
    /\ g \in 0..2
    /\ ks \in {"a", "b"}
    /\ fr \in {1}
    /\ seen \in SUBSET {1}
    /\ mk \in [{"a", "b"} -> 0..2]
    /\ opt \in ([type: {"Ack"}] \cup [type: {"Nak"}] \cup [type: {"Data"}, n: 0..2, w: {1} \cup {none}] \cup [type: {"Col"}, k: {"a", "b"} \cup {none}] \cup [type: {"In"}, r: [n: 0..2, w: {1} \cup {none}]]) \cup {none}
    /\ steps \in 0..3
    /\ A_v \in [A -> 0..2]
    /\ B_v \in [B -> 0..2]
    /\ S_v \in 0..2
    /\ \A c \in B: Len(c0[c]) <= 1 /\ c0[c] \in Seq(([type: {"Ack"}] \cup [type: {"Nak"}] \cup [type: {"Data"}, n: 0..2, w: {1} \cup {none}] \cup [type: {"Col"}, k: {"a", "b"} \cup {none}] \cup [type: {"In"}, r: [n: 0..2, w: {1} \cup {none}]]) \cup {none})
    /\ mc \in 0..3
    /\ ms \in SUBSET {1}

Init ==
    /\ g = 0
    /\ ks = "a"
    /\ fr = 1
    /\ seen = {}
    /\ mk = ("b" :> 1) @@ ("a" :> 0)
    /\ opt = none
    /\ steps = 0
    /\ A_v = [self \in A |-> 0]
    /\ B_v = [self \in B |-> 0]
    /\ S_v = 0
    /\ pc = "start"
    /\ c0 = [self \in B |-> <<>>]
    /\ mc = 0
    /\ ms = {}
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 1 /\ e.msg # none /\ e.msg.type = "Data" THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1) THEN {2} ELSE {}) \cup (matched \cap {1})

Env ==
    /\ steps < 2
    /\ Assert((steps + 1) \in 0..3, "steps would leave its type")
    /\ \E y \in {"a", "b"}:
         /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Env"]
                test == event.kind = "step" /\ event.name = "Act5" /\ event.actor = "B" /\ event.id = 1
            IN  /\ steps' = steps + 1
                /\ c0' = [c0 EXCEPT ![2] = IF Len(c0[2]) < 1 THEN Append(c0[2], [type |-> "Nak"]) ELSE c0[2]]
                /\ ms' = (IF test THEN {} ELSE ms)
                /\ UNCHANGED <<g, ks, fr, seen, mk, opt, A_v, B_v, S_v, pc, mc>>
                /\ Record(<<event, [kind |-> "send", actor |-> none, id |-> none, channel |-> "c0", msg |-> [type |-> "Nak"]]>>, FALSE)

On_Col(self) ==
    /\ c0[self] # <<>>
    /\ LET msg == Head(c0[self])
       IN  /\ msg # none
           /\ msg.type = "Col"
           /\ msg.k # none
           /\ msg.k = "b"
           /\ LET event == [kind |-> "receive", actor |-> "B", id |-> self, channel |-> "c0", msg |-> msg]
                  test == event.kind = "receive" /\ event.actor = "A"
              IN  /\ B_v' = [B_v EXCEPT ![self] = B_v[self]]
                  /\ c0' = [c0 EXCEPT ![self] = Tail(c0[self])]
                  /\ ms' = (IF test THEN ms \cup {event.id} ELSE ms)
                  /\ UNCHANGED <<g, ks, fr, seen, mk, opt, steps, A_v, S_v, pc, mc>>
                  /\ Record(<<event>>, FALSE)

On_x4(self) ==
    /\ c0[self] # <<>>
    /\ LET msg == Head(c0[self])
       IN  /\ \E new_c0 \in {[q \in B |-> IF Len([c0 EXCEPT ![self] = IF Len(Tail(c0[self])) < 1 THEN Append(Tail(c0[self]), msg) ELSE Tail(c0[self])][q]) < 1 THEN Append([c0 EXCEPT ![self] = IF Len(Tail(c0[self])) < 1 THEN Append(Tail(c0[self]), msg) ELSE Tail(c0[self])][q], [type |-> "Ack"]) ELSE [c0 EXCEPT ![self] = IF Len(Tail(c0[self])) < 1 THEN Append(Tail(c0[self]), msg) ELSE Tail(c0[self])][q]]}:
                /\ LET event == [kind |-> "receive", actor |-> "B", id |-> self, channel |-> "c0", msg |-> msg]
                       test == event.kind = "receive" /\ event.actor = "A"
                   IN  /\ c0' = new_c0
                       /\ ms' = (IF test THEN ms \cup {event.id} ELSE ms)
                       /\ UNCHANGED <<g, ks, fr, seen, mk, opt, steps, A_v, B_v, S_v, pc, mc>>
                       /\ Record(<<event, [kind |-> "send", actor |-> "B", id |-> self, channel |-> "c0", msg |-> msg], [kind |-> "send", actor |-> "B", id |-> self, channel |-> "c0", msg |-> [type |-> "Ack"]]>>, FALSE)

Act5(self) ==
    /\ A_v[fr] > B_v[self]
    /\ LET new_c0 == IF Len(IF Len(c0[1]) < 1 THEN Append(c0[1], [type |-> "Col", k |-> "a"]) ELSE c0[1]) < 1 THEN Append(IF Len(c0[1]) < 1 THEN Append(c0[1], [type |-> "Col", k |-> "a"]) ELSE c0[1], [type |-> "Col", k |-> "b"]) ELSE IF Len(c0[1]) < 1 THEN Append(c0[1], [type |-> "Col", k |-> "a"]) ELSE c0[1]
           event == [kind |-> "step", actor |-> "B", id |-> self, name |-> "Act5"]
           test == event.kind = "step" /\ event.name = "Act5" /\ event.actor = "B" /\ event.id = 1
       IN  /\ B_v' = [B_v EXCEPT ![self] = B_v[self]]
           /\ c0' = [c0 EXCEPT ![1] = new_c0]
           /\ ms' = (IF test THEN {} ELSE ms)
           /\ UNCHANGED <<g, ks, fr, seen, mk, opt, steps, A_v, S_v, pc, mc>>
           /\ Record(<<event, [kind |-> "send", actor |-> "B", id |-> self, channel |-> "c0", msg |-> [type |-> "Col", k |-> "a"]], [kind |-> "send", actor |-> "B", id |-> self, channel |-> "c0", msg |-> [type |-> "Col", k |-> "b"]]>>, FALSE)

Ignore(self) ==
    /\ c0[self] # <<>>
    /\ LET msg == Head(c0[self])
       IN  /\ ((msg # none /\ msg.type = "Nak") \/ (msg # none /\ msg.type = "In"))
           /\ c0' = [c0 EXCEPT ![self] = Tail(c0[self])]
           /\ UNCHANGED <<g, ks, fr, seen, mk, opt, steps, A_v, B_v, S_v, pc, mc, ms>>
           /\ Record(<<>>, FALSE)

S_start ==
    /\ pc = "start"
    /\ S_v > 0
    /\ IF \A z \in B: B_v[z] < 2
       THEN /\ LET event == [kind |-> "step", actor |-> "S", id |-> 1, name |-> "start"]
                   test_1 == event.kind = "step" /\ event.name = "Act5" /\ event.actor = "B" /\ event.id = 1
               IN  /\ ks' = ks
                   /\ pc' = "Done"
                   /\ ms' = (IF test_1 THEN {} ELSE ms)
                   /\ UNCHANGED <<g, fr, seen, mk, opt, steps, A_v, B_v, S_v, c0, mc>>
                   /\ Record(<<event>>, FALSE)
       ELSE /\ LET event == [kind |-> "step", actor |-> "S", id |-> 1, name |-> "start"]
                   test_2 == event.kind = "step" /\ event.name = "Act5" /\ event.actor = "B" /\ event.id = 1
               IN  /\ ks' = ks
                   /\ pc' = "l2"
                   /\ ms' = (IF test_2 THEN {} ELSE ms)
                   /\ UNCHANGED <<g, fr, seen, mk, opt, steps, A_v, B_v, S_v, c0, mc>>
                   /\ Record(<<event>>, FALSE)

S_l2 ==
    /\ pc = "l2"
    /\ IF {ks} # {}
       THEN /\ LET event == [kind |-> "step", actor |-> "S", id |-> 1, name |-> "l2"]
                   test_3 == event.kind = "step" /\ event.name = "Act5" /\ event.actor = "B" /\ event.id = 1
               IN  /\ seen' = seen \cup {1}
                   /\ S_v' = Min({g + 1, 2})
                   /\ pc' = "l3"
                   /\ c0' = [c0 EXCEPT ![2] = IF Len(c0[2]) < 1 THEN Append(c0[2], none) ELSE c0[2]]
                   /\ ms' = (IF test_3 THEN {} ELSE ms)
                   /\ UNCHANGED <<g, ks, fr, mk, opt, steps, A_v, B_v, mc>>
                   /\ Record(<<event, [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c0", msg |-> none]>>, FALSE)
       ELSE /\ LET new_c0 == IF Len([q \in B |-> IF Len(c0[q]) < 1 THEN Append(c0[q], [type |-> "Nak"]) ELSE c0[q]][2]) < 1 THEN Append([q \in B |-> IF Len(c0[q]) < 1 THEN Append(c0[q], [type |-> "Nak"]) ELSE c0[q]][2], none) ELSE [q \in B |-> IF Len(c0[q]) < 1 THEN Append(c0[q], [type |-> "Nak"]) ELSE c0[q]][2]
                   event == [kind |-> "step", actor |-> "S", id |-> 1, name |-> "l2"]
                   test_4 == event.kind = "step" /\ event.name = "Act5" /\ event.actor = "B" /\ event.id = 1
               IN  /\ pc' = "l3"
                   /\ c0' = [[q \in B |-> IF Len(c0[q]) < 1 THEN Append(c0[q], [type |-> "Nak"]) ELSE c0[q]] EXCEPT ![2] = new_c0]
                   /\ ms' = (IF test_4 THEN {} ELSE ms)
                   /\ UNCHANGED <<g, ks, fr, seen, mk, opt, steps, A_v, B_v, S_v, mc>>
                   /\ Record(<<event, [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c0", msg |-> [type |-> "Nak"]], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c0", msg |-> none]>>, FALSE)

S_l3 ==
    /\ pc = "l3"
    /\ IF S_v = 1
       THEN /\ LET event == [kind |-> "step", actor |-> "S", id |-> 1, name |-> "l3"]
                   test_5 == event.kind = "step" /\ event.name = "Act5" /\ event.actor = "B" /\ event.id = 1
               IN  /\ S_v' = S_v
                   /\ pc' = "start"
                   /\ c0' = [c0 EXCEPT ![2] = IF Len(c0[2]) < 1 THEN Append(c0[2], none) ELSE c0[2]]
                   /\ ms' = (IF test_5 THEN {} ELSE ms)
                   /\ UNCHANGED <<g, ks, fr, seen, mk, opt, steps, A_v, B_v, mc>>
                   /\ Record(<<event, [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c0", msg |-> none]>>, FALSE)
       ELSE /\ LET event == [kind |-> "step", actor |-> "S", id |-> 1, name |-> "l3"]
                   test_6 == event.kind = "step" /\ event.name = "Act5" /\ event.actor = "B" /\ event.id = 1
               IN  /\ g' = (IF TRUE THEN S_v ELSE g)
                   /\ S_v' = S_v
                   /\ pc' = "start"
                   /\ ms' = (IF test_6 THEN {} ELSE ms)
                   /\ UNCHANGED <<ks, fr, seen, mk, opt, steps, A_v, B_v, c0, mc>>
                   /\ Record(<<event>>, FALSE)

S_process ==
    \/ S_start
    \/ S_l2
    \/ S_l3

Next ==
    \/ Env
    \/ \E self \in B: On_Col(self)
    \/ \E self \in B: On_x4(self)
    \/ \E self \in B: Act5(self)
    \/ \E self \in B: Ignore(self)
    \/ S_process

Spec == Init /\ [][Next]_vars

\* x0
\* Possible if TLC finds this violated.
x0 == TypeOK => ~(ks = "a" /\ g # g)

\* x1
x1 == 2 \notin matched

\* x2
\* Possible if TLC finds this violated.
x2 == TypeOK => ~(fr \in seen /\ g # g)
===================================================================

---- pattern_field_order.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x1

---- pattern_field_order_x0.cfg: x0
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT x0

---- pattern_field_order_x2.cfg: x2
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT x2
