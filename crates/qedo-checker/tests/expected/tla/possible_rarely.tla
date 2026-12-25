-------------------- MODULE possible_rarely --------------------
\* Possible rarely
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Guest == {1}

VARIABLES n, l, who, tries, seat, pc, alive, last, was_n, was_l, was_alive
vars == <<n, l, who, tries, seat, pc, alive, last, was_n, was_l, was_alive>>

Can_Boss_Try ==
    /\ (n = 0 \/ Quot(2, n) = tries + 1) = TRUE
Can_Twice ==
    /\ n * n > 1
Was_Can_Swap ==
    /\ was_n = 2
    /\ 2 \in DOMAIN was_l
Was_Can_Call ==
    TRUE
Was_Can_Let ==
    /\ (\E c \in Guest: ~was_alive[c]) = TRUE
Can_Guest_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ n = 2

TypeOK ==
    /\ n \in 0..2
    /\ Len(l) <= 2 /\ l \in Seq(0..2)
    /\ who \in {1} \cup {none}
    /\ tries \in 0..1
    /\ seat \in [Guest -> 0..1]
    /\ alive \in [Guest -> BOOLEAN]

Init ==
    /\ n = 0
    /\ l = <<>>
    /\ who = none
    /\ tries = 0
    /\ seat \in [Guest -> 0..1]
    /\ pc = [self \in Guest |-> "start"]
    /\ alive = [self \in Guest |-> FALSE]
    /\ last = [events |-> <<>>, ended |-> FALSE]
    /\ was_n = n
    /\ was_l = l
    /\ was_alive = alive

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]
    /\ was_n' = n
    /\ was_l' = l
    /\ was_alive' = alive

Up ==
    /\ n < 2
    /\ n' = n + 1
    /\ l' = <<0, n + 1>>
    /\ UNCHANGED <<who, tries, seat, pc, alive>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Up"]>>, FALSE)

Swap ==
    /\ n = 2
    /\ Assert(2 \in DOMAIN l, "l has no such place")
    /\ l' = [l EXCEPT ![2] = 0]
    /\ UNCHANGED <<n, who, tries, seat, pc, alive>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Swap"]>>, FALSE)

Let ==
    /\ (\E c \in Guest: ~alive[c]) = TRUE
    /\ LET new == Min({c \in Guest: ~alive[c]})
       IN  /\ alive' = [alive EXCEPT ![new] = TRUE]
           /\ UNCHANGED <<n, l, who, tries, seat, pc>>
           /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Let"]>>, FALSE)

Call ==
    /\ who' = 1
    /\ UNCHANGED <<n, l, tries, seat, pc, alive>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Call"]>>, FALSE)

Twice ==
    /\ n * n > 1
    /\ n' = 0
    /\ UNCHANGED <<l, who, tries, seat, pc, alive>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Twice"]>>, FALSE)

Try ==
    /\ (n = 0 \/ Quot(2, n) = tries + 1) = TRUE
    /\ tries' = 1 - tries
    /\ UNCHANGED <<n, l, who, seat, pc, alive>>
    /\ Record(<<[kind |-> "step", actor |-> "Boss", id |-> 1, name |-> "Try"]>>, FALSE)

Guest_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ n = 2
    /\ \E seat_1 \in 0..1:
         /\ seat' = [seat EXCEPT ![self] = seat_1]
         /\ pc' = [pc EXCEPT ![self] = "start"]
         /\ alive' = [alive EXCEPT ![self] = FALSE]
         /\ UNCHANGED <<n, l, who, tries>>
         /\ Record(<<[kind |-> "step", actor |-> "Guest", id |-> self, name |-> "start"]>>, FALSE)

Guest_process(self) ==
    \/ Guest_start(self)

Next ==
    \/ Up
    \/ Swap
    \/ Let
    \/ Call
    \/ Twice
    \/ Try
    \/ \E self \in Guest: Guest_process(self)

\* The run may stop here, so this is no deadlock.
Ended == (Can_Boss_Try /\ Can_Twice) \/ (\A c \in Guest: ~alive[c])
Terminating == Ended = TRUE /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ was_n' = n
    /\ was_l' = l
    /\ was_alive' = alive
    /\ UNCHANGED <<n, l, who, tries, seat, pc, alive>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Up)
    /\ WF_vars(Swap /\ ~ENABLED (Swap /\ UNCHANGED vars))
    /\ WF_vars(Let)
    /\ WF_vars(Call /\ ~ENABLED (Call /\ UNCHANGED vars))
    /\ WF_vars(Twice /\ ~ENABLED (Twice /\ UNCHANGED vars))
    /\ WF_vars(Try /\ ~ENABLED (Try /\ UNCHANGED vars))
    /\ \A self \in Guest: WF_vars(Guest_process(self))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* asked again
asked_again == Can_Twice => n = 2

\* a place
a_place == last.ended \/ ((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Swap" /\ e.actor = none) => Was_Can_Swap)

\* a whole value
a_whole_value == last.ended \/ ((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Call" /\ e.actor = none) => Was_Can_Call)

\* a guest
a_guest == last.ended \/ ((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Let" /\ e.actor = none) => Was_Can_Let)

\* a guest leaves
a_guest_leaves == (\E c \in Guest: Can_Guest_start(c)) => n = 2

\* none tries
none_tries == (Can_Boss_Try /\ who = 1) => who # none

\* a product
a_product == <>(\E now \in {vars}: (~Can_Twice) = TRUE /\ vars = vars)

\* in the end
in_the_end == (\E now \in {vars}: Can_Twice = TRUE /\ vars = vars) ~> (\E now \in {vars}: (~Can_Twice) = TRUE /\ vars = vars)

\* Left out: "no way to say": TLA+ has no `next`.
===============================================================

---- possible_rarely.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT asked_again
INVARIANT a_place
INVARIANT a_whole_value
INVARIANT a_guest
INVARIANT a_guest_leaves
INVARIANT none_tries
PROPERTY a_product
PROPERTY in_the_end

---- left out: no way to say: TLA+ has no `next`
