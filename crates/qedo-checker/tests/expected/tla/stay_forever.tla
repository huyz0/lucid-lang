-------------------- MODULE stay_forever --------------------
\* An order that may stay open
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES paid, cancelled, shipped, due__monitor_, last
vars == <<paid, cancelled, shipped, due__monitor_, last>>

TypeOK ==
    /\ paid \in BOOLEAN
    /\ cancelled \in BOOLEAN
    /\ shipped \in BOOLEAN
    /\ due__monitor_ \in BOOLEAN

Init ==
    /\ paid = FALSE
    /\ cancelled = FALSE
    /\ shipped = FALSE
    /\ due__monitor_ = FALSE
    /\ last = [events |-> <<>>, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]

Pay ==
    /\ ~paid /\ ~cancelled
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Pay"]
           test == event.kind = "step" /\ event.name = "Pay" /\ event.actor = none
           test_1 == event.kind = "step" /\ event.name = "Ship" /\ event.actor = none
       IN  /\ paid' = TRUE
           /\ due__monitor_' = (IF test_1 THEN FALSE ELSE IF test THEN TRUE ELSE due__monitor_)
           /\ UNCHANGED <<cancelled, shipped>>
           /\ Record(<<event>>, FALSE)

Cancel ==
    /\ ~paid /\ ~cancelled
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Cancel"]
           test == event.kind = "step" /\ event.name = "Pay" /\ event.actor = none
           test_1 == event.kind = "step" /\ event.name = "Ship" /\ event.actor = none
       IN  /\ cancelled' = TRUE
           /\ due__monitor_' = (IF test_1 THEN FALSE ELSE IF test THEN TRUE ELSE due__monitor_)
           /\ UNCHANGED <<paid, shipped>>
           /\ Record(<<event>>, FALSE)

Ship ==
    /\ paid /\ ~shipped
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Ship"]
           test == event.kind = "step" /\ event.name = "Pay" /\ event.actor = none
           test_1 == event.kind = "step" /\ event.name = "Ship" /\ event.actor = none
       IN  /\ shipped' = TRUE
           /\ due__monitor_' = (IF test_1 THEN FALSE ELSE IF test THEN TRUE ELSE due__monitor_)
           /\ UNCHANGED <<paid, cancelled>>
           /\ Record(<<event>>, FALSE)

Next ==
    \/ Pay
    \/ Cancel
    \/ Ship

\* A run may stop where none of these is possible.
FairStep ==
    FALSE

\* A run that has stopped where more was possible is no deadlock.
Stopped == last.ended /\ ENABLED Next /\ UNCHANGED vars

\* The run may stop here, so this is no deadlock.
Ended == shipped \/ cancelled
Terminating == Ended = TRUE /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED FairStep
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ UNCHANGED <<paid, cancelled, shipped, due__monitor_>>

Fairness ==
    /\ (WF_vars(Finish) \/ []<><<Next>>_vars \/ []<>(ENABLED (Pay /\ UNCHANGED vars)) \/ []<>(ENABLED (Cancel /\ UNCHANGED vars)) \/ []<>(ENABLED (Ship /\ UNCHANGED vars)))

Spec == Init /\ [][(~last.ended /\ Next) \/ Stopped \/ Terminating \/ Finish]_vars /\ Fairness

\* payment is shipped (not pending forever)
payment_is_shipped_not_pending_forever == [](<>(~due__monitor_))

\* it may never be shipped
it_may_never_be_shipped == paid ~> shipped

\* Left out: "it moves at once or never": TLA+ has no `next`.

\* Left out: "a paid order is shipped at once or never": TLA+ has no `next`.

\* Left out: "it may stay open": TLA+ has no `next`.

\* Left out: "it may never be paid": TLA+ has no `until`.
============================================================

---- stay_forever.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY payment_is_shipped_not_pending_forever
PROPERTY it_may_never_be_shipped

---- left out: it moves at once or never: TLA+ has no `next`

---- left out: a paid order is shipped at once or never: TLA+ has no `next`

---- left out: it may stay open: TLA+ has no `next`

---- left out: it may never be paid: TLA+ has no `until`
