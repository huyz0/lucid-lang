-------------------- MODULE mixed_c27 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE

VARIABLES m, best, sub, ps, was_m
vars == <<m, best, sub, ps, was_m>>

TypeOK ==
    /\ m \in [-2..1 -> 0..1]
    /\ best \in SUBSET (-2..1)
    /\ sub \in SUBSET (SUBSET (0..1))
    /\ ps \in [(0..1) \X BOOLEAN -> 0..1]

Init ==
    /\ m = [x \in -2..1 |-> x % 2]
    /\ best = {}
    /\ sub = {{}}
    /\ ps = [x \in {<<0, FALSE>>, <<0, TRUE>>, <<1, FALSE>>, <<1, TRUE>>} |-> x[1]]
    /\ was_m = m

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_m' = m

F ==
    /\ \E i \in -2..1:
         /\ Assert((-i) - 1 \in DOMAIN [m EXCEPT ![i] = 1 - m[i]], "m has no such place")
         /\ LET new_best == {-j: j \in {j \in -2..1: [m EXCEPT ![i] = 1 - m[i], ![(-i) - 1] = [m EXCEPT ![i] = 1 - m[i]][i]][j] = 1 /\ -j \in -2..1}}
            IN  /\ m' = [m EXCEPT ![i] = 1 - m[i], ![(-i) - 1] = [m EXCEPT ![i] = 1 - m[i]][i]]
                /\ best' = new_best
                /\ UNCHANGED <<sub, ps>>
                /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "F"]>>, FALSE)

G ==
    /\ \E s \in SUBSET {0, 1}:
         /\ s \notin sub
         /\ Cardinality(sub) < 3
         /\ sub' = sub \cup {s}
         /\ UNCHANGED <<m, best, ps>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "G"]>>, FALSE)

H ==
    /\ \E k \in {<<0, FALSE>>, <<0, TRUE>>, <<1, FALSE>>, <<1, TRUE>>}:
         /\ LET pair == k
            IN  /\ ps[k] = pair[1]
                /\ ps' = [ps EXCEPT ![<<pair[1], ~pair[2]>>] = 1 - ps[<<1 - pair[1], pair[2]>>]]
                /\ UNCHANGED <<m, best, sub>>
                /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "H"]>>, FALSE)

Next ==
    \/ F
    \/ G
    \/ H

Spec == Init /\ [][Next]_vars

\* a
\* Possible if TLC finds this violated.
a == TypeOK => ~(\A k \in DOMAIN ps: ps[k] = 1)

\* c
\* Possible if TLC finds this violated.
c == TypeOK => ~(best = {-1, 0, 1})

\* e
e == \A i \in DOMAIN m: m[i] = m[(-i) - 1] \/ was_m = m

\* f
f == \A x \in sub: x \subseteq {0, 1} /\ (x = {} \/ Min(x) >= 0)

\* g
\* Possible if TLC finds this violated.
g == TypeOK => ~({1} \in sub /\ {0} \notin sub /\ {} \in sub)

\* h
h == Max({Cardinality(x): x \in sub}) <= 2
=========================================================

---- mixed_c27.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT e
INVARIANT f
INVARIANT h

---- mixed_c27_a.cfg: a
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a

---- mixed_c27_c.cfg: c
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT c

---- mixed_c27_g.cfg: g
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT g
