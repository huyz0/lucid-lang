-------------------- MODULE left_out_sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With Who = {ana, ben}.
\* With K = User[ben].
\* With V = Of(who: User[ben], n: 1).
\* With T = (User[ben], 1).
\* With R = { who: User[ben], box: Box[User[ben]] }.
\* With S = [{User[ben]}].
\* With M = {User[ben]: Box[User[ben]]}.
\* With J = Hand[3].
\* With H = Helper[2].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Hand == 1..3
Helper == 1..2
User == {"ana", "ben"}
Box == {"ana", "ben"}

VARIABLES x, Hand_z, Helper_z, y, full
vars == <<x, Hand_z, Helper_z, y, full>>

TypeOK ==
    /\ x \in 0..1
    /\ Hand_z \in [Hand -> 0..1]
    /\ Helper_z \in [Helper -> 0..1]
    /\ y \in [User -> 0..1]
    /\ full \in [Box -> 0..1]

Init ==
    /\ x = 0
    /\ Hand_z = [self \in Hand |-> 0]
    /\ Helper_z = [self \in Helper |-> 0]
    /\ y = [self \in User |-> 0]
    /\ full = [self \in Box |-> 0]

F(self) ==
    /\ self = "ben"
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, Hand_z, Helper_z, full>>

Fill(self) ==
    /\ self = [who |-> "ben", box |-> "ben"].box
    /\ full' = [full EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, Hand_z, Helper_z, y>>

Next ==
    \/ \E self \in User: F(self)
    \/ \E self \in Box: Fill(self)

Spec == Init /\ [][Next]_vars

\* only ben
only_ben == \A u \in User: y[u] = 1 => u = "ben"

\* same
same == [type |-> "Of", who |-> "ben", n |-> 1] = [type |-> "Of", who |-> "ben", n |-> 1] /\ <<"ben", 1>>[1] = "ben" /\ [who |-> "ben", box |-> "ben"].who = "ben" /\ <<{"ben"}>> = <<{"ben"}>> /\ (("ben" :> "ben"))["ben"] = [who |-> "ben", box |-> "ben"].box /\ 2 = 2 /\ 3 = 3

\* Left out: "ben": this is a copy of another actor.
=====================================================================

---- left_out_sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_ben
INVARIANT same

---- left out: ben: this is a copy of another actor
-------------------- MODULE left_out_sweep_copies --------------------
\* 
\* Written by `qedo export --tla`.
\* With Who = {ben}.
\* With K = User[ben].
\* With V = Of(who: User[ben], n: 1).
\* With T = (User[ben], 1).
\* With R = { who: User[ben], box: Box[User[ben]] }.
\* With S = [{User[ben]}].
\* With M = {User[ben]: Box[User[ben]]}.
\* With J = Hand[3].
\* With H = Helper[2].
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Hand == 1..3
Helper == 1..2
User == {"ben"}
Box == {"ben"}

VARIABLES x, Hand_z, Helper_z, y, full
vars == <<x, Hand_z, Helper_z, y, full>>

TypeOK ==
    /\ x \in 0..1
    /\ Hand_z \in [Hand -> 0..1]
    /\ Helper_z \in [Helper -> 0..1]
    /\ y \in [User -> 0..1]
    /\ full \in [Box -> 0..1]

Init ==
    /\ x = 0
    /\ Hand_z = [self \in Hand |-> 0]
    /\ Helper_z = [self \in Helper |-> 0]
    /\ y = [self \in User |-> 0]
    /\ full = [self \in Box |-> 0]

F(self) ==
    /\ self = "ben"
    /\ y' = [y EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, Hand_z, Helper_z, full>>

Fill(self) ==
    /\ self = [who |-> "ben", box |-> "ben"].box
    /\ full' = [full EXCEPT ![self] = 1]
    /\ UNCHANGED <<x, Hand_z, Helper_z, y>>

Next ==
    \/ \E self \in User: F(self)
    \/ \E self \in Box: Fill(self)

Spec == Init /\ [][Next]_vars

\* only ben
only_ben == \A u \in User: y[u] = 1 => u = "ben"

\* same
same == [type |-> "Of", who |-> "ben", n |-> 1] = [type |-> "Of", who |-> "ben", n |-> 1] /\ <<"ben", 1>>[1] = "ben" /\ [who |-> "ben", box |-> "ben"].who = "ben" /\ <<{"ben"}>> = <<{"ben"}>> /\ (("ben" :> "ben"))["ben"] = [who |-> "ben", box |-> "ben"].box /\ 2 = 2 /\ 3 = 3

\* Left out: "ben": this is a copy of another actor.
=====================================================================

---- left_out_sweep_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_ben
INVARIANT same

---- left out: ben: this is a copy of another actor
