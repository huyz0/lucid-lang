-------------------- MODULE branching --------------------
\* Branching
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES x, y, stuck, last
vars == <<x, y, stuck, last>>

TypeOK ==
    /\ x \in 0..3
    /\ y \in 0..3
    /\ stuck \in BOOLEAN

Init ==
    /\ x = 0
    /\ y = 3
    /\ stuck = FALSE
    /\ last = [events |-> <<>>, progress |-> FALSE, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, progress |-> progress, ended |-> FALSE]

Move ==
    /\ x < 3 /\ ~stuck
    /\ x' = x + 1
    /\ y' = y - 1
    /\ UNCHANGED stuck
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Move"]>>, TRUE)

Back ==
    /\ x > 0 /\ ~stuck
    /\ x' = x - 1
    /\ y' = y + 1
    /\ UNCHANGED stuck
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Back"]>>, FALSE)

Jam ==
    /\ x = 2
    /\ stuck' = TRUE
    /\ UNCHANGED <<x, y>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Jam"]>>, FALSE)

Spin ==
    /\ stuck
    /\ stuck' = TRUE
    /\ UNCHANGED <<x, y>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Spin"]>>, FALSE)

Next ==
    \/ Move
    \/ Back
    \/ Jam
    \/ Spin

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<x, y, stuck>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Move)
    /\ WF_vars(Back)
    /\ WF_vars(Jam /\ ~ENABLED (Jam /\ UNCHANGED vars))
    /\ WF_vars(Spin /\ ~ENABLED (Spin /\ UNCHANGED vars))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Finish]_vars /\ Fairness

\* sum
sum == [][x' + y' = x + y]_vars

\* bad sum
bad_sum == [][x' + (2 * y') = x + (2 * y)]_vars

\* moves recorded
moves_recorded == last.ended \/ ((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Move" /\ e.actor = none) => x > 0)

\* spins happen
\* Possible if TLC finds this violated.
spins_happen == TypeOK => (last.ended \/ ~(\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Spin" /\ e.actor = none))

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)

\* Left out: "can return": TLA+ cannot say that something stays possible.
=========================================================

---- branching.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT moves_recorded
PROPERTY sum
PROPERTY bad_sum
PROPERTY progress_no_cycle_without_a_progress_step

---- branching_spins_happen.cfg: spins happen
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT spins_happen

---- left out: can return: TLA+ cannot say that something stays possible
