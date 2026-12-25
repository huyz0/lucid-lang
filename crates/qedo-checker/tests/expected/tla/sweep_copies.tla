-------------------- MODULE sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 2.
\* With K = A[1].
\* With L = B[ana].
\* With V = C[B[ben]].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2
C == {"ana", "ben"}
B == {"ana", "ben"}

VARIABLES x, y, z, last
vars == <<x, y, z, last>>

TypeOK ==
    /\ x \in 0..1
    /\ y \in [A -> 0..1]
    /\ z \in [C -> 0..1]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]
    /\ z = [self \in C |-> 0]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_F(self) ==
    /\ self = 1
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, z>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "F"]>>, FALSE)

B_F(self) ==
    /\ self = "ana"
    /\ x' = 1 - x
    /\ UNCHANGED <<y, z>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "F"]>>, FALSE)

Next ==
    \/ \E self \in A: A_F(self)
    \/ \E self \in B: B_F(self)

Spec == Init /\ [][Next]_vars

\* only K
only_K == \A a \in A: y[a] = 1 => a = 1

\* K
\* Possible if TLC finds this violated.
K == TypeOK => ~(y[1] = 1)

\* L
L == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "F" /\ e.actor = "B" /\ e.id = "ana") => "ana" = "ana"
============================================================

---- sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_K
INVARIANT L

---- sweep_copies_K.cfg: K
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT K
-------------------- MODULE sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 2.
\* With K = A[1].
\* With L = B[ben].
\* With V = C[B[ben]].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2
C == {"ana", "ben"}
B == {"ana", "ben"}

VARIABLES x, y, z, last
vars == <<x, y, z, last>>

TypeOK ==
    /\ x \in 0..1
    /\ y \in [A -> 0..1]
    /\ z \in [C -> 0..1]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]
    /\ z = [self \in C |-> 0]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_F(self) ==
    /\ self = 1
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, z>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "F"]>>, FALSE)

B_F(self) ==
    /\ self = "ben"
    /\ x' = 1 - x
    /\ UNCHANGED <<y, z>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "F"]>>, FALSE)

Next ==
    \/ \E self \in A: A_F(self)
    \/ \E self \in B: B_F(self)

Spec == Init /\ [][Next]_vars

\* only K
only_K == \A a \in A: y[a] = 1 => a = 1

\* K
\* Possible if TLC finds this violated.
K == TypeOK => ~(y[1] = 1)

\* L
L == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "F" /\ e.actor = "B" /\ e.id = "ana") => "ben" = "ana"
============================================================

---- sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_K
INVARIANT L

---- sweep_copies_K.cfg: K
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT K
-------------------- MODULE sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 2.
\* With K = A[2].
\* With L = B[ana].
\* With V = C[B[ben]].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2
C == {"ana", "ben"}
B == {"ana", "ben"}

VARIABLES x, y, z, last
vars == <<x, y, z, last>>

TypeOK ==
    /\ x \in 0..1
    /\ y \in [A -> 0..1]
    /\ z \in [C -> 0..1]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]
    /\ z = [self \in C |-> 0]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_F(self) ==
    /\ self = 2
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, z>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "F"]>>, FALSE)

B_F(self) ==
    /\ self = "ana"
    /\ x' = 1 - x
    /\ UNCHANGED <<y, z>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "F"]>>, FALSE)

Next ==
    \/ \E self \in A: A_F(self)
    \/ \E self \in B: B_F(self)

Spec == Init /\ [][Next]_vars

\* only K
only_K == \A a \in A: y[a] = 1 => a = 2

\* K
\* Possible if TLC finds this violated.
K == TypeOK => ~(y[2] = 1)

\* L
L == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "F" /\ e.actor = "B" /\ e.id = "ana") => "ana" = "ana"
============================================================

---- sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_K
INVARIANT L

---- sweep_copies_K.cfg: K
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT K
-------------------- MODULE sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 2.
\* With K = A[2].
\* With L = B[ben].
\* With V = C[B[ben]].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2
C == {"ana", "ben"}
B == {"ana", "ben"}

VARIABLES x, y, z, last
vars == <<x, y, z, last>>

TypeOK ==
    /\ x \in 0..1
    /\ y \in [A -> 0..1]
    /\ z \in [C -> 0..1]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]
    /\ z = [self \in C |-> 0]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_F(self) ==
    /\ self = 2
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, z>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "F"]>>, FALSE)

B_F(self) ==
    /\ self = "ben"
    /\ x' = 1 - x
    /\ UNCHANGED <<y, z>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "F"]>>, FALSE)

Next ==
    \/ \E self \in A: A_F(self)
    \/ \E self \in B: B_F(self)

Spec == Init /\ [][Next]_vars

\* only K
only_K == \A a \in A: y[a] = 1 => a = 2

\* K
\* Possible if TLC finds this violated.
K == TypeOK => ~(y[2] = 1)

\* L
L == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "F" /\ e.actor = "B" /\ e.id = "ana") => "ben" = "ana"
============================================================

---- sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_K
INVARIANT L

---- sweep_copies_K.cfg: K
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT K
-------------------- MODULE sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 3.
\* With K = A[1].
\* With L = B[ana].
\* With V = C[B[ben]].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..3
C == {"ana", "ben"}
B == {"ana", "ben"}

VARIABLES x, y, z, last
vars == <<x, y, z, last>>

TypeOK ==
    /\ x \in 0..1
    /\ y \in [A -> 0..1]
    /\ z \in [C -> 0..1]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]
    /\ z = [self \in C |-> 0]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_F(self) ==
    /\ self = 1
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, z>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "F"]>>, FALSE)

B_F(self) ==
    /\ self = "ana"
    /\ x' = 1 - x
    /\ UNCHANGED <<y, z>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "F"]>>, FALSE)

Next ==
    \/ \E self \in A: A_F(self)
    \/ \E self \in B: B_F(self)

Spec == Init /\ [][Next]_vars

\* only K
only_K == \A a \in A: y[a] = 1 => a = 1

\* K
\* Possible if TLC finds this violated.
K == TypeOK => ~(y[1] = 1)

\* L
L == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "F" /\ e.actor = "B" /\ e.id = "ana") => "ana" = "ana"
============================================================

---- sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_K
INVARIANT L

---- sweep_copies_K.cfg: K
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT K
-------------------- MODULE sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 3.
\* With K = A[1].
\* With L = B[ben].
\* With V = C[B[ben]].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..3
C == {"ana", "ben"}
B == {"ana", "ben"}

VARIABLES x, y, z, last
vars == <<x, y, z, last>>

TypeOK ==
    /\ x \in 0..1
    /\ y \in [A -> 0..1]
    /\ z \in [C -> 0..1]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]
    /\ z = [self \in C |-> 0]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_F(self) ==
    /\ self = 1
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, z>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "F"]>>, FALSE)

B_F(self) ==
    /\ self = "ben"
    /\ x' = 1 - x
    /\ UNCHANGED <<y, z>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "F"]>>, FALSE)

Next ==
    \/ \E self \in A: A_F(self)
    \/ \E self \in B: B_F(self)

Spec == Init /\ [][Next]_vars

\* only K
only_K == \A a \in A: y[a] = 1 => a = 1

\* K
\* Possible if TLC finds this violated.
K == TypeOK => ~(y[1] = 1)

\* L
L == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "F" /\ e.actor = "B" /\ e.id = "ana") => "ben" = "ana"
============================================================

---- sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_K
INVARIANT L

---- sweep_copies_K.cfg: K
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT K
-------------------- MODULE sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 3.
\* With K = A[2].
\* With L = B[ana].
\* With V = C[B[ben]].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..3
C == {"ana", "ben"}
B == {"ana", "ben"}

VARIABLES x, y, z, last
vars == <<x, y, z, last>>

TypeOK ==
    /\ x \in 0..1
    /\ y \in [A -> 0..1]
    /\ z \in [C -> 0..1]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]
    /\ z = [self \in C |-> 0]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_F(self) ==
    /\ self = 2
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, z>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "F"]>>, FALSE)

B_F(self) ==
    /\ self = "ana"
    /\ x' = 1 - x
    /\ UNCHANGED <<y, z>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "F"]>>, FALSE)

Next ==
    \/ \E self \in A: A_F(self)
    \/ \E self \in B: B_F(self)

Spec == Init /\ [][Next]_vars

\* only K
only_K == \A a \in A: y[a] = 1 => a = 2

\* K
\* Possible if TLC finds this violated.
K == TypeOK => ~(y[2] = 1)

\* L
L == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "F" /\ e.actor = "B" /\ e.id = "ana") => "ana" = "ana"
============================================================

---- sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_K
INVARIANT L

---- sweep_copies_K.cfg: K
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT K
-------------------- MODULE sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 3.
\* With K = A[2].
\* With L = B[ben].
\* With V = C[B[ben]].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..3
C == {"ana", "ben"}
B == {"ana", "ben"}

VARIABLES x, y, z, last
vars == <<x, y, z, last>>

TypeOK ==
    /\ x \in 0..1
    /\ y \in [A -> 0..1]
    /\ z \in [C -> 0..1]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]
    /\ z = [self \in C |-> 0]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

A_F(self) ==
    /\ self = 2
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, z>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "F"]>>, FALSE)

B_F(self) ==
    /\ self = "ben"
    /\ x' = 1 - x
    /\ UNCHANGED <<y, z>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> self, name |-> "F"]>>, FALSE)

Next ==
    \/ \E self \in A: A_F(self)
    \/ \E self \in B: B_F(self)

Spec == Init /\ [][Next]_vars

\* only K
only_K == \A a \in A: y[a] = 1 => a = 2

\* K
\* Possible if TLC finds this violated.
K == TypeOK => ~(y[2] = 1)

\* L
L == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "F" /\ e.actor = "B" /\ e.id = "ana") => "ben" = "ana"
============================================================

---- sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_K
INVARIANT L

---- sweep_copies_K.cfg: K
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT K
