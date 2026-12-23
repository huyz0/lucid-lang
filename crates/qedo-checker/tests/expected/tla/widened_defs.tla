-------------------- MODULE widened_defs --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES n, b, c, low, high
vars == <<n, b, c, low, high>>

size(s) == Cardinality(s)
both(p) == p[1] + p[2]
there(o) == o # none
there_2(o) == o # none
same(o) == o = low \/ n = 3
yes(t) == t \/ n = 0
names(s) == "red" \in s
longest(l) == Len(l)

TypeOK ==
    /\ n \in 0..3
    /\ b \in BOOLEAN
    /\ c \in {"red", "green"}
    /\ low \in (0..1) \cup {none}
    /\ high \in (0..3) \cup {none}

Init ==
    /\ n = 0
    /\ b = FALSE
    /\ c = "red"
    /\ low = none
    /\ high = 3

A ==
    /\ n' = (IF n < 2 THEN size({n, 1}) ELSE both(<<n, 1>>) % 4)
    /\ b' = (~b)
    /\ c' = "green"
    /\ UNCHANGED <<low, high>>

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* size
size_2 == (size({n}) + size({1})) + size({1, 2}) = 4

\* both
both_2 == both(<<n, 1>>) + both(<<1, 2>>) = n + 4

\* there
there_3 == there(n) /\ there(1) /\ ~there_2(none)

\* same
same_2 == same(low) /\ ~(same(high) /\ n # 3)

\* yes
yes_2 == yes(TRUE) /\ (yes(b) \/ n # 0 \/ ~b)

\* names
names_2 == names({"red"}) /\ names({c}) = (c = "red")

\* longest
longest_2 == longest(<<n>>) + longest(<<1, 2>>) = 3
============================================================

---- widened_defs.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT size_2
INVARIANT both_2
INVARIANT there_3
INVARIANT same_2
INVARIANT yes_2
INVARIANT names_2
INVARIANT longest_2
