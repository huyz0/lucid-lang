-------------------- MODULE same_names_channels --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

P == 1..2

VARIABLES j, s, g, c, d
vars == <<j, s, g, c, d>>

TypeOK ==
    /\ DOMAIN j = {"a", "b"} /\ (\A k \in DOMAIN j: Len(j[k]) <= 2 /\ j[k] \in Seq(0..2))
    /\ s \in SUBSET (0..2)
    /\ g \in [P -> 0..2]
    /\ \A c_1 \in P: Len(c[c_1]) <= 1 /\ (\A i \in DOMAIN c[c_1]: (c[c_1][i].type = "Sync" /\ (DOMAIN c[c_1][i].w = {"a", "b"} /\ (\A k \in DOMAIN c[c_1][i].w: Len(c[c_1][i].w[k]) <= 2 /\ c[c_1][i].w[k] \in Seq(0..2)))) \/ (c[c_1][i].type = "Got" /\ c[c_1][i].n \in 0..2))
    /\ \A c_1 \in P: Len(d[c_1]) <= 1 /\ (\A i \in DOMAIN d[c_1]: (d[c_1][i].type = "Sync" /\ (DOMAIN d[c_1][i].w = {"a", "b"} /\ (\A k \in DOMAIN d[c_1][i].w: Len(d[c_1][i].w[k]) <= 2 /\ d[c_1][i].w[k] \in Seq(0..2)))) \/ (d[c_1][i].type = "Got" /\ d[c_1][i].n \in 0..2))

Init ==
    /\ j = [x \in {"a", "b"} |-> <<>>]
    /\ s = {0, 1, 2}
    /\ g = [self \in P |-> 0]
    /\ c = [self \in P |-> <<>>]
    /\ d = [self \in P |-> <<>>]

Go(self) ==
    /\ Len(j["a"]) < 2
    /\ (Assert(([type |-> "Sync", w |-> [k \in {"a", "b"} |-> Append(j[k], g[self])]].type = "Sync" /\ (DOMAIN [type |-> "Sync", w |-> [k \in {"a", "b"} |-> Append(j[k], g[self])]].w = {"a", "b"} /\ (\A k_1 \in DOMAIN [type |-> "Sync", w |-> [k \in {"a", "b"} |-> Append(j[k], g[self])]].w: Len([type |-> "Sync", w |-> [k \in {"a", "b"} |-> Append(j[k], g[self])]].w[k_1]) <= 2 /\ [type |-> "Sync", w |-> [k \in {"a", "b"} |-> Append(j[k], g[self])]].w[k_1] \in Seq(0..2)))) \/ ([type |-> "Sync", w |-> [k \in {"a", "b"} |-> Append(j[k], g[self])]].type = "Got" /\ [type |-> "Sync", w |-> [k \in {"a", "b"} |-> Append(j[k], g[self])]].n \in 0..2), "a message would leave its type")) = TRUE
    /\ Len(c[self]) < 1
    /\ c' = [c EXCEPT ![self] = Append(c[self], [type |-> "Sync", w |-> [k \in {"a", "b"} |-> Append(j[k], g[self])]])]
    /\ UNCHANGED <<j, s, g, d>>

All(self) ==
    /\ LET msg == [type |-> "Got", n |-> Cardinality({q \in s: q > 1})]
       IN  /\ (Assert((msg.type = "Sync" /\ (DOMAIN msg.w = {"a", "b"} /\ (\A k \in DOMAIN msg.w: Len(msg.w[k]) <= 2 /\ msg.w[k] \in Seq(0..2)))) \/ (msg.type = "Got" /\ msg.n \in 0..2), "a message would leave its type")) = TRUE
           /\ d' = [q \in P |-> IF Len(d[q]) < 1 THEN Append(d[q], msg) ELSE d[q]]
           /\ UNCHANGED <<j, s, g, c>>

On_Sync(self) ==
    /\ c[self] # <<>>
    /\ LET msg == Head(c[self])
       IN  /\ msg.type = "Sync"
           /\ j' = (IF Len(msg.w["a"]) < 2 THEN msg.w ELSE [k \in {"a", "b"} |-> <<>>])
           /\ c' = [c EXCEPT ![self] = Tail(c[self])]
           /\ UNCHANGED <<s, g, d>>

On_Got(self) ==
    /\ d[(IF Cardinality({msg \in s: msg > 1 /\ g[self] > 5}) + self \in P THEN Cardinality({msg \in s: msg > 1 /\ g[self] > 5}) + self ELSE Assert(FALSE, "there is no such copy of P"))] # <<>>
    /\ LET msg_1 == Head(d[(IF Cardinality({msg \in s: msg > 1 /\ g[self] > 5}) + self \in P THEN Cardinality({msg \in s: msg > 1 /\ g[self] > 5}) + self ELSE Assert(FALSE, "there is no such copy of P"))])
       IN  /\ msg_1.type = "Got"
           /\ LET new_d == Tail(d[(IF Cardinality({msg \in s: msg > 1 /\ g[self] > 5}) + self \in P THEN Cardinality({msg \in s: msg > 1 /\ g[self] > 5}) + self ELSE Assert(FALSE, "there is no such copy of P"))])
              IN  /\ g' = [g EXCEPT ![self] = msg_1.n]
                  /\ d' = [d EXCEPT ![(IF Cardinality({msg \in s: msg > 1 /\ g[self] > 5}) + self \in P THEN Cardinality({msg \in s: msg > 1 /\ g[self] > 5}) + self ELSE Assert(FALSE, "there is no such copy of P"))] = new_d]
                  /\ UNCHANGED <<j, s, c>>

Next ==
    \/ \E self \in P: Go(self)
    \/ \E self \in P: All(self)
    \/ \E self \in P: On_Sync(self)
    \/ \E self \in P: On_Got(self)

Spec == Init /\ [][Next]_vars

\* j
j_2 == Len(j["b"]) <= 2
===================================================================

---- same_names_channels.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT j_2
