-------------------- MODULE coffee_can --------------------
\* Coffee can
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES black, white, last, was_black, was_white
vars == <<black, white, last, was_black, was_white>>

TypeOK ==
    /\ black \in 0..6
    /\ white \in 0..6

Init ==
    /\ black \in 0..6
    /\ white \in 0..6
    /\ last = [ended |-> FALSE]
    /\ was_black = black
    /\ was_white = white
    /\ 1 <= black + white /\ black + white <= 6

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [ended |-> FALSE]
    /\ was_black' = black
    /\ was_white' = white

TwoBlack ==
    /\ black >= 2
    /\ black' = black - 1
    /\ UNCHANGED white
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "TwoBlack"]>>, FALSE)

TwoWhite ==
    /\ white >= 2
    /\ black' = black + 1
    /\ white' = white - 2
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "TwoWhite"]>>, FALSE)

Mixed ==
    /\ black >= 1 /\ white >= 1
    /\ black' = black - 1
    /\ UNCHANGED white
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Mixed"]>>, FALSE)

Next ==
    \/ TwoBlack
    \/ TwoWhite
    \/ Mixed

\* The run may stop here, so this is no deadlock.
Ended == black + white = 1
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [ended |-> TRUE]
    /\ was_black' = black
    /\ was_white' = white
    /\ UNCHANGED <<black, white>>

Fairness ==
    /\ WF_vars(TwoBlack)
    /\ WF_vars(TwoWhite)
    /\ WF_vars(Mixed)
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* the can empties to one bean
the_can_empties_to_one_bean == <>(black + white = 1)

\* white parity is preserved
white_parity_is_preserved == [][white' % 2 = white % 2]_vars

\* beans only go down
beans_only_go_down == last.ended \/ black + white <= was_black + was_white
==========================================================

---- coffee_can.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT beans_only_go_down
PROPERTY the_can_empties_to_one_bean
PROPERTY white_parity_is_preserved
