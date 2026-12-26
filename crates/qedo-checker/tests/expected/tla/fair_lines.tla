-------------------- MODULE fair_lines --------------------
\* Fair lines
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Kid == 1..2
Cat == {"red", "blue"}

VARIABLES box, lamp, note, n, fed, asleep, many, last
vars == <<box, lamp, note, n, fed, asleep, many, last>>

\* What a step has to change to count for a `fair` line.
model == <<box, lamp, note, n, fed, asleep>>

TypeOK ==
    /\ box \in SUBSET (1..3)
    /\ lamp \in BOOLEAN
    /\ note \in 0..1
    /\ n \in [Kid -> 0..2]
    /\ fed \in [Cat -> BOOLEAN]
    /\ asleep \in BOOLEAN
    /\ many \in 0..1

Init ==
    /\ box = {}
    /\ lamp = FALSE
    /\ note = 0
    /\ n = [self \in Kid |-> 0]
    /\ fed = [self \in Cat |-> FALSE]
    /\ asleep = FALSE
    /\ many = 0
    /\ last = [events |-> <<>>, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]

Add ==
    /\ \E k \in 1..3:
         /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Add"]
                test == event.kind = "step" /\ event.name = "Look" /\ event.actor = none
            IN  /\ box' = box \cup {k}
                /\ many' = (IF test THEN 1 - many ELSE many)
                /\ UNCHANGED <<lamp, note, n, fed, asleep>>
                /\ Record(<<event>>, FALSE)

Switch ==
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Switch"]
           test == event.kind = "step" /\ event.name = "Look" /\ event.actor = none
       IN  /\ lamp' = (~lamp)
           /\ many' = (IF test THEN 1 - many ELSE many)
           /\ UNCHANGED <<box, note, n, fed, asleep>>
           /\ Record(<<event>>, FALSE)

Look ==
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Look"]
           test == event.kind = "step" /\ event.name = "Look" /\ event.actor = none
       IN  /\ note' = note
           /\ many' = (IF test THEN 1 - many ELSE many)
           /\ UNCHANGED <<box, lamp, n, fed, asleep>>
           /\ Record(<<event>>, FALSE)

Up(self) ==
    /\ LET event == [kind |-> "step", actor |-> "Kid", id |-> self, name |-> "Up"]
           test == event.kind = "step" /\ event.name = "Look" /\ event.actor = none
       IN  /\ n' = [n EXCEPT ![self] = (n[self] + 1) % 3]
           /\ many' = (IF test THEN 1 - many ELSE many)
           /\ UNCHANGED <<box, lamp, note, fed, asleep>>
           /\ Record(<<event>>, FALSE)

Rest(self) ==
    /\ n[self] > 0
    /\ LET event == [kind |-> "step", actor |-> "Kid", id |-> self, name |-> "Rest"]
           test == event.kind = "step" /\ event.name = "Look" /\ event.actor = none
       IN  /\ n' = [n EXCEPT ![self] = 1]
           /\ many' = (IF test THEN 1 - many ELSE many)
           /\ UNCHANGED <<box, lamp, note, fed, asleep>>
           /\ Record(<<event>>, FALSE)

Feed(self) ==
    /\ lamp
    /\ LET event == [kind |-> "step", actor |-> "Cat", id |-> self, name |-> "Feed"]
           test == event.kind = "step" /\ event.name = "Look" /\ event.actor = none
       IN  /\ fed' = [fed EXCEPT ![self] = TRUE]
           /\ many' = (IF test THEN 1 - many ELSE many)
           /\ UNCHANGED <<box, lamp, note, n, asleep>>
           /\ Record(<<event>>, FALSE)

Sleep ==
    /\ LET event == [kind |-> "step", actor |-> "Dog", id |-> 1, name |-> "Sleep"]
           test == event.kind = "step" /\ event.name = "Look" /\ event.actor = none
       IN  /\ asleep' = TRUE
           /\ many' = (IF test THEN 1 - many ELSE many)
           /\ UNCHANGED <<box, lamp, note, n, fed>>
           /\ Record(<<event>>, FALSE)

Next ==
    \/ Add
    \/ Switch
    \/ Look
    \/ \E self \in Kid: Up(self)
    \/ \E self \in Kid: Rest(self)
    \/ \E self \in Cat: Feed(self)
    \/ Sleep

\* A run may stop where none of these is possible.
FairStep ==
    \/ <<Add>>_model
    \/ <<Look \/ Switch>>_model
    \/ <<Up(1) \/ Rest(1)>>_model
    \/ <<Up(2) \/ Rest(2)>>_model
    \/ <<Feed("red") \/ Sleep>>_model
    \/ <<Feed("blue")>>_model
    \/ <<(\E self \in Kid: Up(self)) \/ Sleep>>_model

\* A run that has stopped where more was possible is no deadlock.
Stopped == last.ended /\ ENABLED Next /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED FairStep
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ UNCHANGED <<box, lamp, note, n, fed, asleep, many>>

Fairness ==
    /\ WF_model(Add)
    /\ WF_model(Look \/ Switch)
    /\ WF_model(Up(1) \/ Rest(1))
    /\ WF_model(Up(2) \/ Rest(2))
    /\ SF_model(Feed("red") \/ Sleep)
    /\ SF_model(Feed("blue"))
    /\ WF_model((\E self \in Kid: Up(self)) \/ Sleep)
    /\ (WF_vars(Finish) \/ []<><<Next>>_vars \/ []<>(ENABLED (Add /\ UNCHANGED vars)) \/ []<>(ENABLED (Switch /\ UNCHANGED vars)) \/ []<>(ENABLED (Look /\ UNCHANGED vars)) \/ []<>(ENABLED ((\E self \in Kid: Up(self)) /\ UNCHANGED vars)) \/ []<>(ENABLED ((\E self \in Kid: Rest(self)) /\ UNCHANGED vars)) \/ []<>(ENABLED ((\E self \in Cat: Feed(self)) /\ UNCHANGED vars)) \/ []<>(ENABLED (Sleep /\ UNCHANGED vars)))

Spec == Init /\ [][(~last.ended /\ Next) \/ Stopped \/ Finish]_vars /\ Fairness

\* all in the box
all_in_the_box == <>(Cardinality(box) = 3 /\ vars = vars)

\* the lamp goes on and off
the_lamp_goes_on_and_off == [](<>lamp)

\* kid 2 goes on
kid_2_goes_on == [](<>(n[2] # 1))

\* the blue cat eats
the_blue_cat_eats == <>fed["blue"]

\* the red cat eats
the_red_cat_eats == <>fed["red"]

\* the dog sleeps
the_dog_sleeps == <>asleep

\* somebody looks
somebody_looks == <>(\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Look" /\ e.actor = none)
==========================================================

---- fair_lines.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY all_in_the_box
PROPERTY the_lamp_goes_on_and_off
PROPERTY kid_2_goes_on
PROPERTY the_blue_cat_eats
PROPERTY the_red_cat_eats
PROPERTY the_dog_sleeps
PROPERTY somebody_looks
