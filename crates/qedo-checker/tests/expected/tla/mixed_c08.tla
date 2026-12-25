-------------------- MODULE mixed_c08 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Abs(n) == IF n < 0 THEN -n ELSE n
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES r, h, s, k
vars == <<r, h, s, k>>

TypeOK ==
    /\ r \in [v: Int, w: 0..2]
    /\ Len(h) <= 2 /\ h \in Seq([v: Int, w: 0..2])
    /\ s \in SUBSET (0..5)
    /\ k \in 0..2

Init ==
    /\ r = [v |-> 0, w |-> 0]
    /\ h = <<>>
    /\ s = {}
    /\ k = 0

A ==
    /\ IF (r.v + 3) \in -6..6
       THEN /\ r' = [r EXCEPT !.v = r.v + 3, !.w = Max({[r EXCEPT !.v = r.v + 3].w - 1, 0})]
            /\ UNCHANGED <<h, s, k>>
       ELSE UNCHANGED vars

B ==
    /\ IF (r.v - 2) \in -6..6
       THEN /\ r' = [r EXCEPT !.v = r.v - 2]
            /\ k' = (IF k < 2 THEN k + 1 ELSE 0)
            /\ UNCHANGED <<h, s>>
       ELSE UNCHANGED vars

D ==
    /\ Len(h) < 2 /\ r.w < 2
    /\ Assert((r.w + 1) \in 0..2, "r would leave its type")
    /\ Assert(Len((<<[r EXCEPT !.w = r.w + 1]>> \o h)) <= 2 /\ (<<[r EXCEPT !.w = r.w + 1]>> \o h) \in Seq([v: Int, w: 0..2]), "h would leave its type")
    /\ IF Len((<<[r EXCEPT !.w = r.w + 1]>> \o h)) <= 2 /\ (<<[r EXCEPT !.w = r.w + 1]>> \o h) \in Seq([v: -6..6, w: 0..2])
       THEN /\ r' = [r EXCEPT !.w = r.w + 1]
            /\ h' = <<[r EXCEPT !.w = r.w + 1]>> \o h
            /\ UNCHANGED <<s, k>>
       ELSE UNCHANGED vars

E ==
    /\ Len(h) = 2
    /\ Assert(2 \in DOMAIN h, "h has no such place")
    /\ IF (h[1].v + h[2].v) \in -6..6
       THEN /\ Assert(1 \in DOMAIN [h EXCEPT ![2].v = h[1].v + h[2].v], "h has no such place")
            /\ LET new_s == s \cup {Abs(x.v) % 6: x \in Elems([h EXCEPT ![2].v = h[1].v + h[2].v, ![1].w = h[1].w - [h EXCEPT ![2].v = h[1].v + h[2].v][1].w])}
                   new_h == <<[h EXCEPT ![2].v = h[1].v + h[2].v, ![1].w = h[1].w - [h EXCEPT ![2].v = h[1].v + h[2].v][1].w][2]>>
               IN  /\ Assert((h[1].w - [h EXCEPT ![2].v = h[1].v + h[2].v][1].w) \in 0..2, "h would leave its type")
                   /\ IF Len(new_h) <= 2 /\ new_h \in Seq([v: -6..6, w: 0..2])
                      THEN /\ h' = new_h
                           /\ s' = new_s
                           /\ UNCHANGED <<r, k>>
                      ELSE UNCHANGED vars
       ELSE UNCHANGED vars

Next ==
    \/ A
    \/ B
    \/ D
    \/ E

Spec == Init /\ [][Next]_vars
=========================================================

---- mixed_c08.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
