-------------------- MODULE client_server_bank --------------------
\* Bank
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Client == 1..2

VARIABLES accounts, expected, pc, to_server, to_client, open, last, was_accounts
vars == <<accounts, expected, pc, to_server, to_client, open, last, was_accounts>>

TypeOK ==
    /\ accounts \in [1..2 -> [balance: 0..20, locked: BOOLEAN]]
    /\ expected \in [Client -> 0..20]
    /\ Len(to_server) <= 2 /\ to_server \in Seq([type: {"Withdraw"}, client: 1..2, amount: 1..10] \cup [type: {"Success"}, balance: 0..20] \cup [type: {"Failure"}, balance: 0..20])
    /\ \A c \in Client: Len(to_client[c]) <= 1 /\ to_client[c] \in Seq([type: {"Withdraw"}, client: 1..2, amount: 1..10] \cup [type: {"Success"}, balance: 0..20] \cup [type: {"Failure"}, balance: 0..20])
    /\ open \in SUBSET (1..2)

Init ==
    /\ accounts = [x \in 1..2 |-> [balance |-> 15, locked |-> FALSE]]
    /\ expected = [self \in Client |-> 15]
    /\ pc = [self \in Client |-> "next_round"]
    /\ to_server = <<>>
    /\ to_client = [self \in Client |-> <<>>]
    /\ open = {}
    /\ last = [ended |-> FALSE]
    /\ was_accounts = accounts

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [ended |-> FALSE]
    /\ was_accounts' = accounts

Client_next_round(self) ==
    /\ pc[self] = "next_round"
    /\ \E amount \in 1..10:
         /\ LET msg == [type |-> "Withdraw", client |-> self, amount |-> amount]
            IN  /\ Len(to_server) < 2
                /\ pc' = [pc EXCEPT ![self] = "wait"]
                /\ to_server' = Append(to_server, msg)
                /\ UNCHANGED <<accounts, expected, to_client, open>>
                /\ Record(<<[kind |-> "step", actor |-> "Client", id |-> self, name |-> "next_round"], [kind |-> "send", actor |-> "Client", id |-> self, channel |-> "to_server", msg |-> msg]>>, FALSE)

Client_wait(self) ==
    /\ pc[self] = "wait"
    /\ to_client[self] # <<>>
    /\ LET msg == Head(to_client[self])
           event == [kind |-> "receive", actor |-> "Client", id |-> self, channel |-> "to_client", msg |-> msg]
           test == event.kind = "receive" /\ event.actor = "Server" /\ event.id = 1 /\ event.msg.type = "Withdraw"
           test_1 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Success"
           test_2 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Failure"
           new_open == (IF test_1 THEN (IF test THEN open \cup {event.msg.client} ELSE open) \ {event.id} ELSE IF test THEN open \cup {event.msg.client} ELSE open) \ {event.id}
       IN  /\ expected' = [expected EXCEPT ![self] = IF msg.type = "Success" THEN msg.balance ELSE IF msg.type = "Failure" THEN msg.balance ELSE expected[self]]
           /\ pc' = [pc EXCEPT ![self] = "next_round"]
           /\ to_client' = [to_client EXCEPT ![self] = Tail(to_client[self])]
           /\ open' = (IF test_2 THEN new_open ELSE IF test_1 THEN (IF test THEN open \cup {event.msg.client} ELSE open) \ {event.id} ELSE IF test THEN open \cup {event.msg.client} ELSE open)
           /\ UNCHANGED <<accounts, to_server>>
           /\ Record(<<[kind |-> "step", actor |-> "Client", id |-> self, name |-> "wait"], event>>, FALSE)

Client_process(self) ==
    \/ Client_next_round(self)
    \/ Client_wait(self)

On_Withdraw ==
    /\ to_server # <<>>
    /\ LET msg == Head(to_server)
       IN  /\ msg.type = "Withdraw"
           /\ LET account == accounts[msg.client]
              IN  /\ IF account.balance - msg.amount >= 10
                     THEN /\ LET msg_2 == [type |-> "Success", balance |-> [accounts EXCEPT ![msg.client].balance = accounts[msg.client].balance - msg.amount][msg.client].balance]
                             IN  /\ Assert((accounts[msg.client].balance - msg.amount) \in 0..20, "accounts would leave its type")
                                 /\ Len(to_client[msg.client]) < 1
                                 /\ LET event == [kind |-> "receive", actor |-> "Server", id |-> 1, channel |-> "to_server", msg |-> msg]
                                        test_1 == event.kind = "receive" /\ event.actor = "Server" /\ event.id = 1 /\ event.msg.type = "Withdraw"
                                        test_2 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Success"
                                        test_3 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Failure"
                                        new_open == (IF test_2 THEN (IF test_1 THEN open \cup {event.msg.client} ELSE open) \ {event.id} ELSE IF test_1 THEN open \cup {event.msg.client} ELSE open) \ {event.id}
                                    IN  /\ accounts' = [accounts EXCEPT ![msg.client].balance = accounts[msg.client].balance - msg.amount]
                                        /\ to_server' = Tail(to_server)
                                        /\ to_client' = [to_client EXCEPT ![msg.client] = Append(to_client[msg.client], msg_2)]
                                        /\ open' = (IF test_3 THEN new_open ELSE IF test_2 THEN (IF test_1 THEN open \cup {event.msg.client} ELSE open) \ {event.id} ELSE IF test_1 THEN open \cup {event.msg.client} ELSE open)
                                        /\ UNCHANGED <<expected, pc>>
                                        /\ Record(<<event, [kind |-> "send", actor |-> "Server", id |-> 1, channel |-> "to_client", msg |-> msg_2]>>, FALSE)
                     ELSE /\ Len(to_client[msg.client]) < 1
                          /\ LET event == [kind |-> "receive", actor |-> "Server", id |-> 1, channel |-> "to_server", msg |-> msg]
                                 test_4 == event.kind = "receive" /\ event.actor = "Server" /\ event.id = 1 /\ event.msg.type = "Withdraw"
                                 test_5 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Success"
                                 test_6 == event.kind = "receive" /\ event.actor = "Client" /\ event.msg.type = "Failure"
                                 new_open_1 == (IF test_5 THEN (IF test_4 THEN open \cup {event.msg.client} ELSE open) \ {event.id} ELSE IF test_4 THEN open \cup {event.msg.client} ELSE open) \ {event.id}
                             IN  /\ to_server' = Tail(to_server)
                                 /\ to_client' = [to_client EXCEPT ![msg.client] = Append(to_client[msg.client], [type |-> "Failure", balance |-> account.balance])]
                                 /\ open' = (IF test_6 THEN new_open_1 ELSE IF test_5 THEN (IF test_4 THEN open \cup {event.msg.client} ELSE open) \ {event.id} ELSE IF test_4 THEN open \cup {event.msg.client} ELSE open)
                                 /\ UNCHANGED <<accounts, expected, pc>>
                                 /\ Record(<<event, [kind |-> "send", actor |-> "Server", id |-> 1, channel |-> "to_client", msg |-> [type |-> "Failure", balance |-> account.balance]]>>, FALSE)

Next ==
    \/ \E self \in Client: Client_process(self)
    \/ On_Withdraw

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Client: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [ended |-> TRUE]
    /\ was_accounts' = accounts
    /\ UNCHANGED <<accounts, expected, pc, to_server, to_client, open>>

Fairness ==
    /\ \A self \in Client: WF_vars(Client_process(self))
    /\ WF_vars(On_Withdraw)
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* every withdrawal is answered (not pending forever)
every_withdrawal_is_answered_not_pending_forever == [](<>(~(1 \in open)))

\* balances stay above the minimum
balances_stay_above_the_minimum == \A c \in 1..2: accounts[c].balance >= 10

\* money only goes down
money_only_goes_down == last.ended \/ (\A c \in 1..2: accounts[c].balance <= was_accounts[c].balance)
==================================================================

---- client_server_bank.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT balances_stay_above_the_minimum
INVARIANT money_only_goes_down
PROPERTY every_withdrawal_is_answered_not_pending_forever
