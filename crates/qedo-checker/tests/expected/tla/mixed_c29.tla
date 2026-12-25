-------------------- MODULE mixed_c29 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE

VARIABLES fs, x, g, was_fs
vars == <<fs, x, g, was_fs>>

pick_(x_1, c) == Cardinality({i \in DOMAIN fs[c].a: LET y == fs[c].a[i] IN y = x_1}) + Sum([d \in {"red", "green"} |-> IF d # c THEN fs[c].b[d] ELSE 0])

TypeOK ==
    /\ DOMAIN fs = {"red", "green"} /\ (\A k \in DOMAIN fs: (Len(fs[k].a) <= 2 /\ fs[k].a \in Seq(0..2)) /\ fs[k].b \in [{"red", "green"} -> 0..2])
    /\ x \in 0..2
    /\ g \in {"red", "green"} \cup {none}

Init ==
    /\ fs = [x_1 \in {"red", "green"} |-> [a |-> <<>>, b |-> [x_2 \in {"red", "green"} |-> 0]]]
    /\ x = 0
    /\ g = none
    /\ was_fs = fs

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_fs' = fs

A ==
    /\ \E x_ \in {"red", "green"}:
         /\ \E y \in {"red", "green"}:
              /\ LET x1 == pick_(x, x_)
                     v == x1 % 3
                     v2 == [fs EXCEPT ![x_].b[y] = v][y].b[x_]
                     v2_1 == [fs EXCEPT ![x_].b[y] = v][x_].b[y]
                     v_1 == Len(fs[y].a)
                 IN  /\ \E new_fs \in {IF ~(x1 > 0) /\ Len(fs[y].a) < 2 THEN (Cardinality({i \in DOMAIN [fs EXCEPT ![y].a = <<v_1>> \o fs[y].a][y].a: LET y_1 == [fs EXCEPT ![y].a = <<v_1>> \o fs[y].a][y].a[i] IN y_1 = v_1}) + Sum([d \in {"red", "green"} |-> IF d # y THEN [fs EXCEPT ![y].a = <<v_1>> \o fs[y].a][y].b[d] ELSE 0])) % 3 ELSE none}:
                          /\ \E new_x \in {IF ~(x1 > 0) /\ Len(fs[y].a) < 2 THEN Min({Cardinality({i \in DOMAIN [fs EXCEPT ![y].a = <<v_1>> \o fs[y].a, ![x_].b[y] = new_fs][y].a: LET y_1 == [fs EXCEPT ![y].a = <<v_1>> \o fs[y].a, ![x_].b[y] = new_fs][y].a[i] IN y_1 = 0}) + Sum([d \in {"red", "green"} |-> IF d # y THEN [fs EXCEPT ![y].a = <<v_1>> \o fs[y].a, ![x_].b[y] = new_fs][y].b[d] ELSE 0]), 2}) ELSE none}:
                               /\ LET test == (IF g = <<"red", "green">>[1] THEN <<"red", "green">>[2] ELSE <<"red", "green">>[1]) # none
                                      new_fs_1 == (IF g # none THEN [fs EXCEPT ![g].b[<<"red", "green">>[1]] = fs[<<"red", "green">>[2]].b[g]] ELSE fs)[<<"green", "green">>[2]].b[IF g = <<"red", "green">>[1] THEN <<"red", "green">>[2] ELSE <<"red", "green">>[1]]
                                      new_fs_2 == IF test THEN [(IF g # none THEN [fs EXCEPT ![g].b[<<"red", "green">>[1]] = fs[<<"red", "green">>[2]].b[g]] ELSE fs) EXCEPT ![IF g = <<"red", "green">>[1] THEN <<"red", "green">>[2] ELSE <<"red", "green">>[1]].b[<<"green", "green">>[1]] = new_fs_1] ELSE IF g # none THEN [fs EXCEPT ![g].b[<<"red", "green">>[1]] = fs[<<"red", "green">>[2]].b[g]] ELSE fs
                                      new_fs_3 == IF test THEN [(IF g # none THEN [fs EXCEPT ![g].b[<<"red", "green">>[1]] = fs[<<"red", "green">>[2]].b[g]] ELSE fs) EXCEPT ![IF g = <<"red", "green">>[1] THEN <<"red", "green">>[2] ELSE <<"red", "green">>[1]].b[<<"green", "green">>[1]] = new_fs_1] ELSE IF g # none THEN [fs EXCEPT ![g].b[<<"red", "green">>[1]] = fs[<<"red", "green">>[2]].b[g]] ELSE fs
                                      new_g == IF (IF g = <<"red", "green">>[1] THEN <<"red", "green">>[2] ELSE <<"red", "green">>[1]) = <<"green", "green">>[1] THEN <<"green", "green">>[2] ELSE <<"green", "green">>[1]
                                      new_fs_4 == IF x1 > 0 THEN [fs EXCEPT ![x_].b[y] = v, ![y].a = IF v = 2 THEN <<v2>> ELSE fs[y].a, ![x_].a = IF v = 2 THEN [fs EXCEPT ![x_].b[y] = v, ![y].a = IF v = 2 THEN <<v2>> ELSE fs[y].a][x_].a ELSE [fs EXCEPT ![x_].b[y] = v][y].a] ELSE IF Len(fs[y].a) < 2 THEN [fs EXCEPT ![y].a = <<v_1>> \o fs[y].a, ![x_].b[y] = new_fs] ELSE new_fs_3
                                      new_fs_5 == IF x1 > 0 THEN [fs EXCEPT ![x_].b[y] = v, ![y].a = IF v = 2 THEN <<v2>> ELSE fs[y].a, ![x_].a = IF v = 2 THEN [fs EXCEPT ![x_].b[y] = v, ![y].a = IF v = 2 THEN <<v2>> ELSE fs[y].a][x_].a ELSE [fs EXCEPT ![x_].b[y] = v][y].a] ELSE IF Len(fs[y].a) < 2 THEN [fs EXCEPT ![y].a = <<v_1>> \o fs[y].a, ![x_].b[y] = new_fs] ELSE new_fs_3
                                  IN  /\ (~(x1 > 0) => (Len(fs[y].a) < 2 => Assert(Len((<<v_1>> \o fs[y].a)) <= 2 /\ (<<v_1>> \o fs[y].a) \in Seq(0..2), "fs would leave its type")))
                                      /\ (~(x1 > 0) => (~(Len(fs[y].a) < 2) => (g # none => Assert(g \in DOMAIN fs, "fs has no such place"))))
                                      /\ (~(x1 > 0) => (~(Len(fs[y].a) < 2) => (test => Assert((IF g = <<"red", "green">>[1] THEN <<"red", "green">>[2] ELSE <<"red", "green">>[1]) \in DOMAIN (IF g # none THEN [fs EXCEPT ![g].b[<<"red", "green">>[1]] = fs[<<"red", "green">>[2]].b[g]] ELSE fs), "fs has no such place"))))
                                      /\ fs' = new_fs_5
                                      /\ x' = (IF x1 > 0 THEN IF v = 2 THEN x ELSE v2_1 ELSE IF Len(fs[y].a) < 2 THEN new_x ELSE x)
                                      /\ g' = (IF x1 > 0 THEN g ELSE IF Len(fs[y].a) < 2 THEN g ELSE new_g)
                                      /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, FALSE)

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* a
\* Possible if TLC finds this violated.
a == TypeOK => ~(fs["red"].a = <<1, 0>> /\ fs["green"].b["red"] = 1)

\* b
b == \A c \in {"red", "green"}: pick_(0, c) >= pick_(0, c) - x

\* c
c_2 == \A c \in {"red", "green"}: Cardinality({c_1 \in {"red", "green"}: fs[c_1].b[c_1] = 2}) <= 2

\* d
\* Possible if TLC finds this violated.
d_2 == TypeOK => ~(\E c, d \in {"red", "green"}: c # d /\ (fs[c] = fs[d] /\ fs[c].a # <<>>))

\* e
e == fs["red"].a = was_fs["red"].a \/ (\A x_1 \in Elems(fs["red"].a): x_1 \in {0, 1, 2})
=========================================================

---- mixed_c29.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT b
INVARIANT c_2
INVARIANT e

---- mixed_c29_a.cfg: a
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a

---- mixed_c29_d_2.cfg: d
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT d_2
