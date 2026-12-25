-------------------- MODULE expressions --------------------
\* Expressions
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Person == {"ana", "ben"}
Helper == {1}

VARIABLES l, m, said, heard, pc, alive, net, last, matched, matched_2
vars == <<l, m, said, heard, pc, alive, net, last, matched, matched_2>>

chatty(self) == said[self] > 0 /\ said[self] <= 2
bob_absent == 0

TypeOK ==
    /\ Len(l) <= 2 /\ l \in Seq(0..2)
    /\ m \in [{"ana", "ben"} -> BOOLEAN]
    /\ said \in [Person -> 0..2]
    /\ heard \in [{"ana", "ben"} -> 0..2]
    /\ alive \in [Helper -> BOOLEAN]
    /\ Len(net) <= 1 /\ net \in Seq([type: {"Hi"}, from: {"ana", "ben"}] \cup [type: {"Bye"}])

Init ==
    /\ l = <<1, 2>>
    /\ m = ("ben" :> FALSE) @@ ("ana" :> TRUE)
    /\ said = [self \in Person |-> 0]
    /\ heard = [x \in {"ana", "ben"} |-> 0]
    /\ pc = [self \in Helper |-> "start"]
    /\ alive = [self \in Helper |-> FALSE]
    /\ net = <<>>
    /\ last = [events |-> <<>>]
    /\ matched = {}
    /\ matched_2 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "Person" /\ e.id = "ana" /\ e.msg.type = "Hi" THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "receive" /\ e.actor = "Listener" /\ e.id = 1 /\ e.msg.type = "Bye") THEN {2} ELSE {}) \cup (matched \cap {1})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "send" /\ e.actor = "Person" /\ e.id = "ana" /\ e.msg.type = "Bye" THEN {1} ELSE {})

Talk(self) ==
    /\ (said[self] < 2 /\ (said[self] = 0 \/ chatty(self))) = TRUE
    /\ Len(net) < 1
    /\ said' = [said EXCEPT ![self] = said[self] + 1]
    /\ net' = Append(net, [type |-> "Hi", from |-> self])
    /\ UNCHANGED <<l, m, heard, pc, alive>>
    /\ Record(<<[kind |-> "step", actor |-> "Person", id |-> self, name |-> "Talk"], [kind |-> "send", actor |-> "Person", id |-> self, channel |-> "net", msg |-> [type |-> "Hi", from |-> self]]>>, FALSE)

On_Hi ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg.type = "Hi"
           /\ heard' = [heard EXCEPT ![msg.from] = heard[msg.from] + 1]
           /\ net' = Tail(net)
           /\ UNCHANGED <<l, m, said, pc, alive>>
           /\ Record(<<[kind |-> "receive", actor |-> "Listener", id |-> 1, channel |-> "net", msg |-> msg]>>, FALSE)

Helper_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ pc' = [pc EXCEPT ![self] = "work"]
    /\ UNCHANGED <<l, m, said, heard, alive, net>>
    /\ Record(<<[kind |-> "step", actor |-> "Helper", id |-> self, name |-> "start"]>>, FALSE)

Helper_work(self) ==
    /\ alive[self]
    /\ pc[self] = "work"
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED <<l, m, said, heard, net>>
    /\ Record(<<[kind |-> "step", actor |-> "Helper", id |-> self, name |-> "work"]>>, FALSE)

Helper_process(self) ==
    \/ Helper_start(self)
    \/ Helper_work(self)

Next ==
    \/ \E self \in Person: Talk(self)
    \/ On_Hi
    \/ \E self \in Helper: Helper_process(self)

Spec == Init /\ [][Next]_vars

\* membership
membership == 1 \in Elems(l) /\ "ana" \in DOMAIN m /\ ~(bob_absent \in Elems(l)) /\ Cardinality(DOMAIN m) = 2 /\ {} = {} /\ <<>> = <<>>

\* keyed actors
keyed_actors == "ana" \in {"ana"} /\ heard["ana"] = heard["ana"]

\* maps go through their keys
maps_go_through_their_keys == (\A k \in DOMAIN m: k \in {"ana", "ben"}) /\ Cardinality({k \in DOMAIN m: m[k]}) = 1

\* negation
negation == -said["ana"] <= 0 /\ 1 = 1

\* comprehensions
comprehensions == SelectSeq(l, LAMBDA x: x > 1) = <<2>> /\ [k \in {k \in {"ana", "ben"}: m[k]} |-> 1] = ("ana" :> 1) /\ Sum([i \in DOMAIN l |-> LET x == l[i] IN x]) = 3

\* chatty
\* Possible if TLC finds this violated.
chatty_2 == TypeOK => ~(\E p \in Person: said[p] = 2)

\* sends and receives
sends_and_receives == 2 \notin matched

\* the message must match too
the_message_must_match_too == 1 \notin matched_2

\* anyone receives
\* Possible if TLC finds this violated.
anyone_receives == TypeOK => ~(\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "Listener" /\ e.id = 1 /\ e.msg.type = "Hi" /\ e.msg.from = "ben")

\* any person sends
\* Possible if TLC finds this violated.
any_person_sends == TypeOK => ~(\E e \in Elems(last.events): e.kind = "send" /\ e.actor = "Person" /\ e.msg.type = "Hi" /\ e.msg.from = "ana")

\* state event
\* Possible if TLC finds this violated.
state_event == TypeOK => ~(\E e \in Elems(last.events): heard["ana"] = 2)

\* pool copies are not at work until spawned
pool_copies_are_not_at_work_until_spawned == ~(alive[1] /\ pc[1] = "work")
===========================================================

---- expressions.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT membership
INVARIANT keyed_actors
INVARIANT maps_go_through_their_keys
INVARIANT negation
INVARIANT comprehensions
INVARIANT sends_and_receives
INVARIANT the_message_must_match_too
INVARIANT pool_copies_are_not_at_work_until_spawned

---- expressions_chatty_2.cfg: chatty
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT chatty_2

---- expressions_anyone_receives.cfg: anyone receives
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT anyone_receives

---- expressions_any_person_sends.cfg: any person sends
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT any_person_sends

---- expressions_state_event.cfg: state event
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT state_event
