-------------------- MODULE names_with_other_values --------------------
\* Names with other values
\* Written by `qedo export --tla`.
\* With N = 1.
\* With Ops = {read}.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
P == 1..2

VARIABLES turn, holder, done, last_2, m
vars == <<turn, holder, done, last_2, m>>

after_first(i) == turn = i
free(h) == h = none
any_free(t) == \E q \in Elems(t): q = none
nobody(p, n) == <<p, n>> = <<none, 0>> \/ none \in Elems(<<p, p>>)
writes(t) == \E o \in t: o = "write"
total(f) == Sum([k \in DOMAIN f |-> f[k]])

TypeOK ==
    /\ turn \in 0..1
    /\ holder \in P \cup {none}
    /\ done \in 0..2
    /\ last_2 \in {"read", "write"}
    /\ m \in [1..2 -> 0..1]

Init ==
    /\ turn = 0
    /\ holder = none
    /\ done = 0
    /\ last_2 = "read"
    /\ m = (2 :> 1) @@ (1 :> 0)

Do ==
    /\ \E op \in {"read"}:
         /\ (op # "write" \/ done = 0) = TRUE
         /\ <<op, turn>> # <<"write", 1>> /\ "write" \notin Elems(<<last_2, last_2>>)
         /\ done' = (IF op = "read" THEN 1 ELSE IF op = "write" THEN 2 ELSE done)
         /\ last_2' = op
         /\ UNCHANGED <<turn, holder, m>>

Take ==
    /\ \E p \in P:
         /\ holder' = p
         /\ UNCHANGED <<turn, done, last_2, m>>

Next ==
    \/ Do
    \/ Take

Spec == Init /\ [][Next]_vars

\* not after
not_after == ~(\E i \in 2..1: after_first(i))

\* free
\* Possible if TLC finds this violated.
free_2 == TypeOK => ~free(holder)

\* taken
\* Possible if TLC finds this violated.
taken == TypeOK => ~(~free(holder))

\* one free
one_free == any_free(<<holder, holder>>) = nobody(holder, 0)

\* writes
writes_2 == done = 2 => writes({last_2})

\* total
total_2 == total(m) = 1
=======================================================================

---- names_with_other_values.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT not_after
INVARIANT one_free
INVARIANT writes_2
INVARIANT total_2

---- names_with_other_values_free_2.cfg: free
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT free_2

---- names_with_other_values_taken.cfg: taken
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT taken
-------------------- MODULE names_with_other_values --------------------
\* Names with other values
\* Written by `qedo export --tla`.
\* With N = 1.
\* With Ops = {read, write}.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
P == 1..2

VARIABLES turn, holder, done, last_2, m
vars == <<turn, holder, done, last_2, m>>

after_first(i) == turn = i
free(h) == h = none
any_free(t) == \E q \in Elems(t): q = none
nobody(p, n) == <<p, n>> = <<none, 0>> \/ none \in Elems(<<p, p>>)
writes(t) == \E o \in t: o = "write"
total(f) == Sum([k \in DOMAIN f |-> f[k]])

TypeOK ==
    /\ turn \in 0..1
    /\ holder \in P \cup {none}
    /\ done \in 0..2
    /\ last_2 \in {"read", "write"}
    /\ m \in [1..2 -> 0..1]

Init ==
    /\ turn = 0
    /\ holder = none
    /\ done = 0
    /\ last_2 = "read"
    /\ m = (2 :> 1) @@ (1 :> 0)

Do ==
    /\ \E op \in {"read", "write"}:
         /\ (op # "write" \/ done = 0) = TRUE
         /\ <<op, turn>> # <<"write", 1>> /\ "write" \notin Elems(<<last_2, last_2>>)
         /\ done' = (IF op = "read" THEN 1 ELSE IF op = "write" THEN 2 ELSE done)
         /\ last_2' = op
         /\ UNCHANGED <<turn, holder, m>>

Take ==
    /\ \E p \in P:
         /\ holder' = p
         /\ UNCHANGED <<turn, done, last_2, m>>

Next ==
    \/ Do
    \/ Take

Spec == Init /\ [][Next]_vars

\* not after
not_after == ~(\E i \in 2..1: after_first(i))

\* free
\* Possible if TLC finds this violated.
free_2 == TypeOK => ~free(holder)

\* taken
\* Possible if TLC finds this violated.
taken == TypeOK => ~(~free(holder))

\* one free
one_free == any_free(<<holder, holder>>) = nobody(holder, 0)

\* writes
writes_2 == done = 2 => writes({last_2})

\* total
total_2 == total(m) = 1
=======================================================================

---- names_with_other_values.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT not_after
INVARIANT one_free
INVARIANT writes_2
INVARIANT total_2

---- names_with_other_values_free_2.cfg: free
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT free_2

---- names_with_other_values_taken.cfg: taken
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT taken
-------------------- MODULE names_with_other_values --------------------
\* Names with other values
\* Written by `qedo export --tla`.
\* With N = 3.
\* With Ops = {read}.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
P == 1..2

VARIABLES turn, holder, done, last_2, m
vars == <<turn, holder, done, last_2, m>>

after_first(i) == turn = i
free(h) == h = none
any_free(t) == \E q \in Elems(t): q = none
nobody(p, n) == <<p, n>> = <<none, 0>> \/ none \in Elems(<<p, p>>)
writes(t) == \E o \in t: o = "write"
total(f) == Sum([k \in DOMAIN f |-> f[k]])

TypeOK ==
    /\ turn \in 0..3
    /\ holder \in P \cup {none}
    /\ done \in 0..2
    /\ last_2 \in {"read", "write"}
    /\ m \in [1..2 -> 0..1]

Init ==
    /\ turn = 0
    /\ holder = none
    /\ done = 0
    /\ last_2 = "read"
    /\ m = (2 :> 1) @@ (1 :> 0)

Do ==
    /\ \E op \in {"read"}:
         /\ (op # "write" \/ done = 0) = TRUE
         /\ <<op, turn>> # <<"write", 1>> /\ "write" \notin Elems(<<last_2, last_2>>)
         /\ done' = (IF op = "read" THEN 1 ELSE IF op = "write" THEN 2 ELSE done)
         /\ last_2' = op
         /\ UNCHANGED <<turn, holder, m>>

Take ==
    /\ \E p \in P:
         /\ holder' = p
         /\ UNCHANGED <<turn, done, last_2, m>>

Next ==
    \/ Do
    \/ Take

Spec == Init /\ [][Next]_vars

\* not after
not_after == ~(\E i \in 2..3: after_first(i))

\* free
\* Possible if TLC finds this violated.
free_2 == TypeOK => ~free(holder)

\* taken
\* Possible if TLC finds this violated.
taken == TypeOK => ~(~free(holder))

\* one free
one_free == any_free(<<holder, holder>>) = nobody(holder, 0)

\* writes
writes_2 == done = 2 => writes({last_2})

\* total
total_2 == total(m) = 1
=======================================================================

---- names_with_other_values.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT not_after
INVARIANT one_free
INVARIANT writes_2
INVARIANT total_2

---- names_with_other_values_free_2.cfg: free
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT free_2

---- names_with_other_values_taken.cfg: taken
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT taken
-------------------- MODULE names_with_other_values --------------------
\* Names with other values
\* Written by `qedo export --tla`.
\* With N = 3.
\* With Ops = {read, write}.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
P == 1..2

VARIABLES turn, holder, done, last_2, m
vars == <<turn, holder, done, last_2, m>>

after_first(i) == turn = i
free(h) == h = none
any_free(t) == \E q \in Elems(t): q = none
nobody(p, n) == <<p, n>> = <<none, 0>> \/ none \in Elems(<<p, p>>)
writes(t) == \E o \in t: o = "write"
total(f) == Sum([k \in DOMAIN f |-> f[k]])

TypeOK ==
    /\ turn \in 0..3
    /\ holder \in P \cup {none}
    /\ done \in 0..2
    /\ last_2 \in {"read", "write"}
    /\ m \in [1..2 -> 0..1]

Init ==
    /\ turn = 0
    /\ holder = none
    /\ done = 0
    /\ last_2 = "read"
    /\ m = (2 :> 1) @@ (1 :> 0)

Do ==
    /\ \E op \in {"read", "write"}:
         /\ (op # "write" \/ done = 0) = TRUE
         /\ <<op, turn>> # <<"write", 1>> /\ "write" \notin Elems(<<last_2, last_2>>)
         /\ done' = (IF op = "read" THEN 1 ELSE IF op = "write" THEN 2 ELSE done)
         /\ last_2' = op
         /\ UNCHANGED <<turn, holder, m>>

Take ==
    /\ \E p \in P:
         /\ holder' = p
         /\ UNCHANGED <<turn, done, last_2, m>>

Next ==
    \/ Do
    \/ Take

Spec == Init /\ [][Next]_vars

\* not after
not_after == ~(\E i \in 2..3: after_first(i))

\* free
\* Possible if TLC finds this violated.
free_2 == TypeOK => ~free(holder)

\* taken
\* Possible if TLC finds this violated.
taken == TypeOK => ~(~free(holder))

\* one free
one_free == any_free(<<holder, holder>>) = nobody(holder, 0)

\* writes
writes_2 == done = 2 => writes({last_2})

\* total
total_2 == total(m) = 1
=======================================================================

---- names_with_other_values.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT not_after
INVARIANT one_free
INVARIANT writes_2
INVARIANT total_2

---- names_with_other_values_free_2.cfg: free
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT free_2

---- names_with_other_values_taken.cfg: taken
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT taken
