-------------------- MODULE constant_conditions --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(s) == {s[i]: i \in DOMAIN s}
Idle == 1..2
Plain == 1..2

VARIABLES x, W_ok, pc, Plain_ok
vars == <<x, W_ok, pc, Plain_ok>>

any_ok == TRUE
late(i) == 3 > 5
same(i) == 3 < 5
outer(i) == late(i)
big(i) == i > 1
none_of(i) == SelectSeq(<<1, 2>>, LAMBDA k: k > 3)

TypeOK ==
    /\ x \in 0..1
    /\ W_ok \in BOOLEAN
    /\ Plain_ok \in [Plain -> BOOLEAN]

Init ==
    /\ x = 0
    /\ W_ok = FALSE
    /\ pc = [self \in Idle |-> "start"]
    /\ Plain_ok = [self \in Plain |-> FALSE]

A ==
    /\ x' = 1
    /\ UNCHANGED <<W_ok, pc, Plain_ok>>

Go ==
    /\ W_ok' = (~W_ok)
    /\ UNCHANGED <<x, pc, Plain_ok>>

Idle_start(self) ==
    /\ pc[self] = "start"
    /\ x = 1
    /\ pc' = [pc EXCEPT ![self] = "b"]
    /\ UNCHANGED <<x, W_ok, Plain_ok>>

Idle_b(self) ==
    /\ pc[self] = "b"
    /\ pc' = [pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<x, W_ok, Plain_ok>>

Idle_process(self) ==
    \/ Idle_start(self)
    \/ Idle_b(self)

Next ==
    \/ A
    \/ Go
    \/ \E self \in Idle: Idle_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Idle: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(A /\ ~ENABLED (A /\ UNCHANGED vars))
    /\ WF_vars(Go /\ ~ENABLED (Go /\ UNCHANGED vars))
    /\ \A self \in Idle: WF_vars(Idle_process(self))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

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
used == big(x) ~> x = 0

\* a list
a_list == ((\E i \in Elems(none_of(x)): i = 1) = TRUE /\ vars = vars) ~> x = 1

\* before
before == (3 > 5 /\ vars = vars) ~> x = 1

\* no process
no_process == (FALSE /\ vars = vars) ~> x = 0

\* done
done == <>(pc[1] = "Done")

\* at
at == x = 1 ~> (pc[1] = "b" \/ pc[1] = "Done")

\* copy
copy == (~W_ok) ~> W_ok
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
