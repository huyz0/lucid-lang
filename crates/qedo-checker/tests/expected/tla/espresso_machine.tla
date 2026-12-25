-------------------- MODULE espresso_machine --------------------
\* Espresso machine
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES mode, cups, pc, pass_through, to_maker, to_panel
vars == <<mode, cups, pc, pass_through, to_maker, to_panel>>

TypeOK ==
    /\ mode \in {"warming", "ready", "grinding", "brewing", "steaming", "error"}
    /\ cups \in 0..3
    /\ pass_through \in BOOLEAN
    /\ Len(to_maker) <= 1 /\ to_maker \in Seq({"WarmUp", "Grind", "Brew", "SteamOn", "SteamOff"})
    /\ Len(to_panel) <= 1 /\ to_panel \in Seq({"WarmedUp", "Ground", "Brewed", "NoWater", "NoBeans", "HeaterBroken"})

Init ==
    /\ mode = "warming"
    /\ cups = 0
    /\ pc = "start"
    /\ pass_through = FALSE
    /\ to_maker = <<>>
    /\ to_panel = <<>>

Panel_start ==
    /\ pc = "start"
    /\ Len(to_maker) < 1
    /\ pc' = "wait_warm"
    /\ to_maker' = Append(to_maker, "WarmUp")
    /\ UNCHANGED <<mode, cups, pass_through, to_panel>>

Panel_wait_warm ==
    /\ pc = "wait_warm"
    /\ to_panel # <<>>
    /\ LET msg == Head(to_panel)
       IN  /\ msg = "WarmedUp"
           /\ mode' = "ready"
           /\ pc' = "idle"
           /\ to_panel' = Tail(to_panel)
           /\ UNCHANGED <<cups, pass_through, to_maker>>

Panel_idle ==
    /\ pc = "idle"
    /\ mode = "ready"
    /\ \E wants_steam \in {TRUE, FALSE}:
         /\ IF wants_steam
            THEN /\ Len(to_maker) < 1
                 /\ mode' = "steaming"
                 /\ pc' = "steam"
                 /\ to_maker' = Append(to_maker, "SteamOn")
                 /\ UNCHANGED <<cups, pass_through, to_panel>>
            ELSE /\ Len(to_maker) < 1
                 /\ mode' = "grinding"
                 /\ pc' = "wait_grind"
                 /\ to_maker' = Append(to_maker, "Grind")
                 /\ UNCHANGED <<cups, pass_through, to_panel>>

Panel_wait_grind ==
    /\ pc = "wait_grind"
    /\ to_panel # <<>>
    /\ LET msg == Head(to_panel)
       IN  /\ IF msg = "Ground"
              THEN /\ Len(to_maker) < 1
                   /\ mode' = "brewing"
                   /\ pc' = "wait_brew"
                   /\ to_maker' = Append(to_maker, "Brew")
                   /\ to_panel' = Tail(to_panel)
                   /\ UNCHANGED <<cups, pass_through>>
              ELSE /\ mode' = "error"
                   /\ pc' = "clear_error"
                   /\ to_panel' = Tail(to_panel)
                   /\ UNCHANGED <<cups, pass_through, to_maker>>

Panel_clear_error ==
    /\ pc = "clear_error"
    /\ mode' = "ready"
    /\ pc' = "idle"
    /\ UNCHANGED <<cups, pass_through, to_maker, to_panel>>

Panel_wait_brew ==
    /\ pc = "wait_brew"
    /\ to_panel # <<>>
    /\ LET msg == Head(to_panel)
       IN  /\ msg = "Brewed"
           /\ mode' = "ready"
           /\ cups' = Min({cups + 1, 3})
           /\ pc' = "idle"
           /\ to_panel' = Tail(to_panel)
           /\ UNCHANGED <<pass_through, to_maker>>

Panel_steam ==
    /\ pc = "steam"
    /\ Len(to_maker) < 1
    /\ mode' = "ready"
    /\ pc' = "idle"
    /\ to_maker' = Append(to_maker, "SteamOff")
    /\ UNCHANGED <<cups, pass_through, to_panel>>

Panel_process ==
    \/ Panel_start
    \/ Panel_wait_warm
    \/ Panel_idle
    \/ Panel_wait_grind
    \/ Panel_clear_error
    \/ Panel_wait_brew
    \/ Panel_steam

On_WarmUp ==
    /\ to_maker # <<>>
    /\ LET msg == Head(to_maker)
       IN  /\ msg = "WarmUp"
           /\ Len(to_panel) < 1
           /\ to_maker' = Tail(to_maker)
           /\ to_panel' = Append(to_panel, "WarmedUp")
           /\ UNCHANGED <<mode, cups, pc, pass_through>>

On_Grind ==
    /\ to_maker # <<>>
    /\ LET msg == Head(to_maker)
       IN  /\ msg = "Grind"
           /\ \E has_beans \in {TRUE, FALSE}:
                /\ Len(to_panel) < 1
                /\ to_maker' = Tail(to_maker)
                /\ to_panel' = Append(to_panel, IF has_beans THEN "Ground" ELSE "NoBeans")
                /\ UNCHANGED <<mode, cups, pc, pass_through>>

On_Brew ==
    /\ to_maker # <<>>
    /\ LET msg == Head(to_maker)
       IN  /\ msg = "Brew"
           /\ Len(to_panel) < 1
           /\ to_maker' = Tail(to_maker)
           /\ to_panel' = Append(to_panel, "Brewed")
           /\ UNCHANGED <<mode, cups, pc, pass_through>>

On_SteamOn ==
    /\ to_maker # <<>>
    /\ LET msg == Head(to_maker)
       IN  /\ msg = "SteamOn"
           /\ pass_through' = TRUE
           /\ to_maker' = Tail(to_maker)
           /\ UNCHANGED <<mode, cups, pc, to_panel>>

On_SteamOff ==
    /\ to_maker # <<>>
    /\ LET msg == Head(to_maker)
       IN  /\ msg = "SteamOff"
           /\ pass_through' = FALSE
           /\ to_maker' = Tail(to_maker)
           /\ UNCHANGED <<mode, cups, pc, to_panel>>

Next ==
    \/ Panel_process
    \/ On_WarmUp
    \/ On_Grind
    \/ On_Brew
    \/ On_SteamOn
    \/ On_SteamOff

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* never brews while steaming
never_brews_while_steaming == ~(mode = "brewing" /\ pass_through)

\* coffee is possible
\* Possible if TLC finds this violated.
coffee_is_possible == TypeOK => ~(cups = 1)
================================================================

---- espresso_machine.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT never_brews_while_steaming

---- espresso_machine_coffee_is_possible.cfg: coffee is possible
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT coffee_is_possible
