```
actor Transfer count 2:
    process:
        a = alice
        then read_bob
        b = bob
        then write
        alice = a - 10
        bob = b + 10

expect "money is conserved": always alice + bob == 100
```

Two transfers run at the same time. Is the money always conserved?
