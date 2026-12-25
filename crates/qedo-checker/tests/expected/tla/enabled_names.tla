-------------------- MODULE enabled_names --------------------
\* Names in a message
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES log, turns, parts, last_2, got, c, asks
vars == <<log, turns, parts, last_2, got, c, asks>>

Sends_S_Go(Fits(_)) ==
    /\ Len(c) < 1
    /\ Fits([kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> "ben"])
Sends_S_Tell(Fits(_)) ==
    /\ Len(asks) < 1
    /\ Fits([kind |-> "send", actor |-> "S", id |-> 1, channel |-> "asks", msg |-> [type |-> "Of", who |-> "ben"]])
via(ana) == (Sends_S_Go(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg = ana) \/ Sends_S_Tell(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg = ana))
Can_S_Go ==
    /\ Len(c) < 1
via_2(ana) == (Sends_S_Go(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg = ana) \/ Sends_S_Tell(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg = ana))
Can_S_Tell ==
    /\ Len(asks) < 1
Can_S_Log ==
    /\ (LET now == Append(log, 1) IN now = now)
    /\ Len(Append(log, 1)) <= 2 /\ Append(log, 1) \in Seq(0..1)
    /\ (turns + 1) \in 0..3

TypeOK ==
    /\ Len(log) <= 2 /\ log \in Seq(0..1)
    /\ turns \in 0..3
    /\ parts \in [{"ana", "ben"} -> 0..1]
    /\ last_2 \in 0..3
    /\ got \in 0..1
    /\ Len(c) <= 1 /\ c \in Seq({"ana", "ben"})
    /\ Len(asks) <= 1 /\ asks \in Seq([type: {"Of"}, who: {"ana", "ben"}] \cup [type: {"Stop"}] \cup [type: {"cat"}])

Init ==
    /\ log = <<>>
    /\ turns = 0
    /\ parts = [x \in {"ana", "ben"} |-> 0]
    /\ last_2 = 0
    /\ got = 0
    /\ c = <<>>
    /\ asks = <<>>

Go ==
    /\ Len(c) < 1
    /\ c' = Append(c, "ben")
    /\ UNCHANGED <<log, turns, parts, last_2, got, asks>>

Tell ==
    /\ Len(asks) < 1
    /\ asks' = Append(asks, [type |-> "Of", who |-> "ben"])
    /\ UNCHANGED <<log, turns, parts, last_2, got, c>>

Log ==
    /\ log' = Append(log, 1)
    /\ turns' = turns + 1
    /\ parts' = [parts EXCEPT !["ana"] = 1]
    /\ last_2' = 2
    /\ UNCHANGED <<got, c, asks>>

On__ ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ got' = 1
           /\ c' = Tail(c)
           /\ UNCHANGED <<log, turns, parts, last_2, asks>>

S_On__ ==
    /\ asks # <<>>
    /\ LET msg == Head(asks)
       IN  /\ got' = 0
           /\ asks' = Tail(asks)
           /\ UNCHANGED <<log, turns, parts, last_2, c>>

Next ==
    \/ Go
    \/ Tell
    \/ Log
    \/ On__
    \/ S_On__

Spec == Init /\ [][Next]_vars

View == <<got, c, asks>>

\* a parameter
a_parameter == via("ben") = Can_S_Go /\ ~via_2("ana")

\* a name
a_name == \A ana \in {"ben"}: Can_S_Tell = (Sends_S_Go(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "Of" /\ e.msg.who = ana) \/ Sends_S_Tell(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "Of" /\ e.msg.who = ana))

\* a value
a_value == ~(Sends_S_Go(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg = "ana") \/ Sends_S_Tell(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"c"} /\ e.msg = "ana")) /\ ~(Sends_S_Go(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "Of" /\ e.msg.who = "ana") \/ Sends_S_Tell(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "Of" /\ e.msg.who = "ana"))

\* a variant
a_variant == ~(Sends_S_Go(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "Stop") \/ Sends_S_Tell(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "Stop")) /\ Can_S_Tell = (Sends_S_Go(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "Of") \/ Sends_S_Tell(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "Of"))

\* another name
another_name == ~(Sends_S_Go(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "cat") \/ Sends_S_Tell(LAMBDA e: e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"asks"} /\ e.msg.type = "cat"))

\* a full log
a_full_log == Can_S_Log
=============================================================

---- enabled_names.cfg
SPECIFICATION Spec
CONSTANT none = none
VIEW View
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT a_parameter
INVARIANT a_name
INVARIANT a_value
INVARIANT a_variant
INVARIANT another_name
INVARIANT a_full_log
