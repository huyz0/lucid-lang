-------------------- MODULE readers_writers --------------------
\* Readers and writers
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Reader == 1..3
Writer == 1..2

VARIABLES readers, writer, Reader_pc, Writer_pc
vars == <<readers, writer, Reader_pc, Writer_pc>>

TypeOK ==
    /\ readers \in SUBSET Reader
    /\ writer \in Writer \cup {none}

Init ==
    /\ readers = {}
    /\ writer = none
    /\ Reader_pc = [self \in Reader |-> "start"]
    /\ Writer_pc = [self \in Writer |-> "start"]

Reader_start(self) ==
    /\ Reader_pc[self] = "start"
    /\ writer = none
    /\ readers' = readers \cup {self}
    /\ Reader_pc' = [Reader_pc EXCEPT ![self] = "reading"]
    /\ UNCHANGED <<writer, Writer_pc>>

Reader_reading(self) ==
    /\ Reader_pc[self] = "reading"
    /\ readers' = readers \ {self}
    /\ Reader_pc' = [Reader_pc EXCEPT ![self] = "start"]
    /\ UNCHANGED <<writer, Writer_pc>>

Reader_process(self) ==
    \/ Reader_start(self)
    \/ Reader_reading(self)

Writer_start(self) ==
    /\ Writer_pc[self] = "start"
    /\ writer = none /\ readers = {}
    /\ writer' = self
    /\ Writer_pc' = [Writer_pc EXCEPT ![self] = "writing"]
    /\ UNCHANGED <<readers, Reader_pc>>

Writer_writing(self) ==
    /\ Writer_pc[self] = "writing"
    /\ writer' = none
    /\ Writer_pc' = [Writer_pc EXCEPT ![self] = "start"]
    /\ UNCHANGED <<readers, Reader_pc>>

Writer_process(self) ==
    \/ Writer_start(self)
    \/ Writer_writing(self)

Next ==
    \/ \E self \in Reader: Reader_process(self)
    \/ \E self \in Writer: Writer_process(self)

\* The run may stop here, so this is no deadlock.
Ended == (\A c \in Reader: Reader_pc[c] = "Done") /\ (\A c \in Writer: Writer_pc[c] = "Done")
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* writers are alone
writers_are_alone == writer = none \/ readers = {}

\* one writer at a time
one_writer_at_a_time ==
    /\ ~(Writer_pc[1] = "writing" /\ Writer_pc[2] = "writing")
    /\ ~(Writer_pc[2] = "writing" /\ Writer_pc[1] = "writing")

\* writers may starve
\* Possible if TLC finds this violated.
writers_may_starve == TypeOK => ~(\E w \in Writer: Writer_pc[w] = "start")
===============================================================

---- readers_writers.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT writers_are_alone
INVARIANT one_writer_at_a_time

---- readers_writers_writers_may_starve.cfg: writers may starve
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT writers_may_starve
