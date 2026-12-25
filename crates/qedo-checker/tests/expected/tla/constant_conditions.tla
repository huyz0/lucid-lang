-------------------- MODULE constant_conditions --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Server == {[n |-> 1, up |-> FALSE], [n |-> 2, up |-> FALSE]}
Numbered == 1..2
Idle == 1..2
Plain == 1..2

VARIABLES x, t, up, id, other, W_ok, pc, Plain_ok, last
vars == <<x, t, up, id, other, W_ok, pc, Plain_ok, last>>

any_ok == TRUE
late(i) == 3 > 5
same(i) == 3 < 5
outer(i) == late(i)
big(i) == i > 1
none_of(i) == SelectSeq(<<1, 2>>, LAMBDA k: k > 3)

TypeOK ==
    /\ x \in 0..1
    /\ t \in (0..1) \X (0..1)
    /\ up \in [Server -> BOOLEAN]
    /\ id \in [Numbered -> 0..3]
    /\ other \in [Numbered -> 0..1]
    /\ W_ok \in BOOLEAN
    /\ Plain_ok \in [Plain -> BOOLEAN]

Init ==
    /\ x = 0
    /\ t = <<0, 0>>
    /\ up = [self \in Server |-> FALSE]
    /\ id = [self \in Numbered |-> 3]
    /\ other = [self \in Numbered |-> 0]
    /\ W_ok = FALSE
    /\ pc = [self \in Idle |-> "start"]
    /\ Plain_ok = [self \in Plain |-> FALSE]
    /\ last = [events |-> <<>>, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]

A ==
    /\ x' = 1
    /\ UNCHANGED <<t, up, id, other, W_ok, pc, Plain_ok>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, FALSE)

Start(self) ==
    /\ up' = [up EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<x, t, id, other, W_ok, pc, Plain_ok>>
    /\ Record(<<[kind |-> "step", actor |-> "Server", id |-> self, name |-> "Start"]>>, FALSE)

Go ==
    /\ W_ok' = (~W_ok)
    /\ UNCHANGED <<x, t, up, id, other, pc, Plain_ok>>
    /\ Record(<<[kind |-> "step", actor |-> "W", id |-> 1, name |-> "Go"]>>, FALSE)

Idle_start(self) ==
    /\ pc[self] = "start"
    /\ x = 1
    /\ pc' = [pc EXCEPT ![self] = "b"]
    /\ UNCHANGED <<x, t, up, id, other, W_ok, Plain_ok>>
    /\ Record(<<[kind |-> "step", actor |-> "Idle", id |-> self, name |-> "start"]>>, FALSE)

Idle_b(self) ==
    /\ pc[self] = "b"
    /\ pc' = [pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<x, t, up, id, other, W_ok, Plain_ok>>
    /\ Record(<<[kind |-> "step", actor |-> "Idle", id |-> self, name |-> "b"]>>, FALSE)

Idle_process(self) ==
    \/ Idle_start(self)
    \/ Idle_b(self)

Next ==
    \/ A
    \/ \E self \in Server: Start(self)
    \/ Go
    \/ \E self \in Idle: Idle_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Idle: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ UNCHANGED <<x, t, up, id, other, W_ok, pc, Plain_ok>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(A /\ ~ENABLED (A /\ UNCHANGED vars))
    /\ \A self \in Server: WF_vars(Start(self) /\ ~ENABLED (Start(self) /\ UNCHANGED vars))
    /\ WF_vars(Go /\ ~ENABLED (Go /\ UNCHANGED vars))
    /\ \A self \in Idle: WF_vars(Idle_process(self))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* field
field == ([ok |-> FALSE, n |-> 1].ok /\ vars = vars) ~> x = 0

\* good field
good_field == x = 1 ~> ([ok |-> TRUE, n |-> 1].ok /\ vars = vars)

\* never late
never_late == ~(<>([ok |-> FALSE, n |-> 1].ok /\ vars = vars))

\* in a list
in_a_list == x = 1 ~> (any_ok /\ vars = vars)

\* in a map
in_a_map == (((1 :> [ok |-> FALSE, n |-> 1]))[1].ok /\ vars = vars) ~> x = 0

\* in a tuple
in_a_tuple == ((\E p \in {<<1, [ok |-> FALSE, n |-> 1]>>}: p[2].ok) = TRUE /\ vars = vars) ~> x = 0

\* built
built == ([ok |-> 3 > 5, n |-> 1].ok /\ vars = vars) ~> x = 0

\* argument
argument == (late(x) /\ vars = vars) ~> x = 0

\* good argument
good_argument == x = 1 ~> (same(x) /\ vars = vars)

\* through another
through_another == (outer(x) /\ vars = vars) ~> x = 0

\* used
used == (big(x) /\ vars = vars) ~> x = 0

\* a list
a_list == ((\E i \in Elems(none_of(x)): i = 1) = TRUE /\ vars = vars) ~> x = 1

\* before
before == (3 > 5 /\ vars = vars) ~> x = 1

\* no process
no_process == (FALSE /\ vars = vars) ~> x = 0

\* done
done == <>(pc[1] = "Done" /\ vars = vars)

\* at
at == x = 1 ~> ((pc[1] = "b" \/ pc[1] = "Done") /\ vars = vars)

\* copy
copy == (~W_ok) ~> W_ok

\* every copy
every_copy == (\A s \in Server: ~up[s]) = TRUE ~> (\E s \in Server: up[s]) = TRUE

\* step before
step_before == ((\E e \in Elems(<<>>): e.kind = "step" /\ e.name = "A" /\ e.actor = none) /\ vars = vars) ~> x = 5

\* through a definition
through_a_definition == ((\E e \in Elems(<<>>): e.kind = "step" /\ e.name = "A" /\ e.actor = none) /\ vars = vars) ~> x = 5

\* key
key == ((\E s \in Server: s.up) = TRUE /\ vars = vars) ~> (\A s \in Server: ~up[s]) = TRUE

\* number
number == (1 = 2 /\ vars = vars) ~> x = 0

\* size
size == (Len(t) = 3 /\ vars = vars) ~> x = 0

\* of records
of_records == ((\E l \in {[ok |-> FALSE, n |-> 1], [ok |-> FALSE, n |-> 2]}: l.ok) = TRUE /\ vars = vars) ~> x = 0
===================================================================

---- constant_conditions.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY field
PROPERTY good_field
PROPERTY never_late
PROPERTY in_a_list
PROPERTY in_a_map
PROPERTY in_a_tuple
PROPERTY built
PROPERTY argument
PROPERTY good_argument
PROPERTY through_another
PROPERTY used
PROPERTY a_list
PROPERTY before
PROPERTY no_process
PROPERTY done
PROPERTY at
PROPERTY copy
PROPERTY every_copy
PROPERTY step_before
PROPERTY through_a_definition
PROPERTY key
PROPERTY number
PROPERTY size
PROPERTY of_records
