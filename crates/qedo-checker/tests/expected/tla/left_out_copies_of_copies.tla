-------------------- MODULE left_out_copies_of_copies --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Client == {"ana", "ben"}
Helper == {"ana", "ben"}

VARIABLES s, m, l, o, mc
vars == <<s, m, l, o, mc>>

TypeOK ==
    /\ s \in SUBSET {"ana", "ben"}
    /\ m \in [{"ana", "ben"} -> BOOLEAN]
    /\ Len(l) <= 2 /\ l \in Seq({"ana", "ben"})
    /\ o \in {"ana", "ben"} \cup {none}
    /\ mc \in [Client -> BOOLEAN]

Init ==
    /\ s = {"ana", "ben"}
    /\ m = ("ben" :> TRUE) @@ ("ana" :> TRUE)
    /\ l = <<"ana", "ben">>
    /\ o = "ana"
    /\ mc = [x \in Client |-> TRUE]

Next ==
    FALSE

Spec == Init /\ [][Next]_vars

\* names
names == \A c \in Client: c \in s /\ c \in DOMAIN m /\ c \in DOMAIN m /\ c \in Elems(l)

\* one name
one_name == \E c \in Client: c = o /\ o = c

\* Left out: "set": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "map": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "keys": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "list": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "equal": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "other way round": this mixes copies of an actor with other values that are written the same in TLA+.
=========================================================================

---- left_out_copies_of_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT names
INVARIANT one_name

---- left out: set: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: map: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: keys: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: list: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: equal: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: other way round: this mixes copies of an actor with other values that are written the same in TLA+
