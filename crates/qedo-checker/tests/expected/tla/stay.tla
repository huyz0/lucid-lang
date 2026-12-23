-------------------- MODULE stay --------------------
\* A request that may never come
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES lit, asked, loud, served, last
vars == <<lit, asked, loud, served, last>>

TypeOK ==
    /\ lit \in BOOLEAN
    /\ asked \in BOOLEAN
    /\ loud \in BOOLEAN
    /\ served \in BOOLEAN

Init ==
    /\ lit = FALSE
    /\ asked = FALSE
    /\ loud = FALSE
    /\ served = FALSE
    /\ last = [progress |-> FALSE, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [progress |-> progress, ended |-> FALSE]

Light ==
    /\ ~lit
    /\ lit' = TRUE
    /\ UNCHANGED <<asked, loud, served>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Light"]>>, FALSE)

Ask ==
    /\ ~asked
    /\ asked' = TRUE
    /\ UNCHANGED <<lit, loud, served>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Ask"]>>, FALSE)

Shout ==
    /\ asked /\ ~loud
    /\ loud' = TRUE
    /\ UNCHANGED <<lit, asked, served>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Shout"]>>, FALSE)

Serve ==
    /\ asked
    /\ served' = TRUE
    /\ UNCHANGED <<lit, asked, loud>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Serve"]>>, TRUE)

Next ==
    \/ Light
    \/ Ask
    \/ Shout
    \/ Serve

\* A run may stop where none of these is possible.
FairStep ==
    \/ Light
    \/ Serve

\* A run that has stopped where more was possible is no deadlock.
Stopped == last.ended /\ ENABLED Next /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED FairStep
    /\ last' = [progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<lit, asked, loud, served>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ (SF_vars(Light) \/ []<>(ENABLED (Light /\ UNCHANGED vars)))
    /\ WF_vars(Serve /\ ~ENABLED (Serve /\ UNCHANGED vars))
    /\ (WF_vars(Finish) \/ []<><<Next>>_vars \/ []<>(ENABLED (Ask /\ UNCHANGED vars)) \/ []<>(ENABLED (Shout /\ UNCHANGED vars)))

Spec == Init /\ [][(~last.ended /\ Next) \/ Stopped \/ Finish]_vars /\ Fairness

\* a request may never come
a_request_may_never_come == <>asked

\* the light goes on before the wait
the_light_goes_on_before_the_wait == <>lit

\* a request is served
a_request_is_served == asked ~> served

\* nobody has to shout
nobody_has_to_shout == served ~> loud

\* a request can come
\* Possible if TLC finds this violated.
a_request_can_come == TypeOK => ~asked

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)
====================================================

---- stay.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY a_request_may_never_come
PROPERTY the_light_goes_on_before_the_wait
PROPERTY a_request_is_served
PROPERTY nobody_has_to_shout
PROPERTY progress_no_cycle_without_a_progress_step

---- stay_a_request_can_come.cfg: a request can come
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_request_can_come
