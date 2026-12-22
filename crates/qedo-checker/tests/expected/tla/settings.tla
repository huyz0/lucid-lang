-------------------- MODULE settings --------------------
\* Settings
\* Written by `qedo export --tla`.
\* With N = 1.
\* With Top = 2.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

W == {1}

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in Int
    /\ y \in 0..2

Init ==
    /\ x = 0
    /\ y = 0

Down ==
    /\ x > 0
    /\ y' = (y + 1) % (2 + 1)
    /\ UNCHANGED x

Up(self) ==
    /\ x' = x + self
    /\ UNCHANGED y

Next ==
    \/ Down
    \/ \E self \in W: Up(self)

Spec == Init /\ [][Next]_vars

Explored == y < 3

\* `int` is only explored from -4 to 4.
InBounds ==
    /\ x \in -4..4
IntBound == InBounds'

\* x small
x_small == InBounds => x <= 6

\* y possible
\* Possible if TLC finds this violated.
y_possible == InBounds => ~(y = 2)
========================================================

---- settings.cfg
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
ACTION_CONSTRAINT IntBound
INVARIANT TypeOK
INVARIANT x_small

---- settings_y_possible.cfg: y possible
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
ACTION_CONSTRAINT IntBound
INVARIANT y_possible
-------------------- MODULE settings --------------------
\* Settings
\* Written by `qedo export --tla`.
\* With N = 1.
\* With Top = 3.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

W == {1}

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in Int
    /\ y \in 0..3

Init ==
    /\ x = 0
    /\ y = 0

Down ==
    /\ x > 0
    /\ y' = (y + 1) % (3 + 1)
    /\ UNCHANGED x

Up(self) ==
    /\ x' = x + self
    /\ UNCHANGED y

Next ==
    \/ Down
    \/ \E self \in W: Up(self)

Spec == Init /\ [][Next]_vars

Explored == y < 3

\* `int` is only explored from -4 to 4.
InBounds ==
    /\ x \in -4..4
IntBound == InBounds'

\* x small
x_small == InBounds => x <= 6

\* y possible
\* Possible if TLC finds this violated.
y_possible == InBounds => ~(y = 3)
========================================================

---- settings.cfg
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
ACTION_CONSTRAINT IntBound
INVARIANT TypeOK
INVARIANT x_small

---- settings_y_possible.cfg: y possible
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
ACTION_CONSTRAINT IntBound
INVARIANT y_possible
-------------------- MODULE settings --------------------
\* Settings
\* Written by `qedo export --tla`.
\* With N = 2.
\* With Top = 2.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

W == 1..2

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in Int
    /\ y \in 0..2

Init ==
    /\ x = 0
    /\ y = 0

Down ==
    /\ x > 0
    /\ y' = (y + 1) % (2 + 1)
    /\ UNCHANGED x

Up(self) ==
    /\ x' = x + self
    /\ UNCHANGED y

Next ==
    \/ Down
    \/ \E self \in W: Up(self)

Spec == Init /\ [][Next]_vars

Explored == y < 3

\* `int` is only explored from -4 to 4.
InBounds ==
    /\ x \in -4..4
IntBound == InBounds'

\* x small
x_small == InBounds => x <= 6

\* y possible
\* Possible if TLC finds this violated.
y_possible == InBounds => ~(y = 2)
========================================================

---- settings.cfg
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
ACTION_CONSTRAINT IntBound
INVARIANT TypeOK
INVARIANT x_small

---- settings_y_possible.cfg: y possible
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
ACTION_CONSTRAINT IntBound
INVARIANT y_possible
-------------------- MODULE settings --------------------
\* Settings
\* Written by `qedo export --tla`.
\* With N = 2.
\* With Top = 3.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

W == 1..2

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in Int
    /\ y \in 0..3

Init ==
    /\ x = 0
    /\ y = 0

Down ==
    /\ x > 0
    /\ y' = (y + 1) % (3 + 1)
    /\ UNCHANGED x

Up(self) ==
    /\ x' = x + self
    /\ UNCHANGED y

Next ==
    \/ Down
    \/ \E self \in W: Up(self)

Spec == Init /\ [][Next]_vars

Explored == y < 3

\* `int` is only explored from -4 to 4.
InBounds ==
    /\ x \in -4..4
IntBound == InBounds'

\* x small
x_small == InBounds => x <= 6

\* y possible
\* Possible if TLC finds this violated.
y_possible == InBounds => ~(y = 3)
========================================================

---- settings.cfg
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
ACTION_CONSTRAINT IntBound
INVARIANT TypeOK
INVARIANT x_small

---- settings_y_possible.cfg: y possible
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
ACTION_CONSTRAINT IntBound
INVARIANT y_possible
