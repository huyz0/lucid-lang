#!/bin/sh
# Run from the workspace root with the helper tools and bank classpaths built.
set -eu
: "${LUCID:?Set LUCID to an absolute path to the native CLI}"
root=$PWD
export LUCID_SYMBOLS_HOME="$root/tools/symbols"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
jvm=libs/jvm/examples/bank-kotlin
tar -cf - Cargo.toml Cargo.lock crates libs/go "$jvm/src" "$jvm/build/lucid" web/lucid-trace/examples web/lucid-trace/src web/lucid-trace/tsconfig.json web/lucid-trace/package.json | (cd "$tmp" && tar -xf -)
cd "$tmp"
ln -s "$root/web/node_modules" web/node_modules
check() {
    echo "Checking $2"
    sed -i '/[cC]heckpoint(.*lucid:generated/d' "$2"
    code=0
    "$LUCID" instrument "$1" --impl "$3" --action Teller.transfer --check || code=$?
    test "$code" = 1
    "$LUCID" instrument "$1" --impl "$3" --action Teller.transfer --write
    cmp "$1" "$root/$1"
    cmp "$2" "$root/$2"

    # Optional negative proof. Only the helper in this disposable copy changes.
    if [ -n "${LUCID_HELPER_DIR:-}" ]; then
        sed -i 's/value + 9/value + 8/' "$4"
        code=0
        "$LUCID" prove "$1" --compiler --impl "$5" --action Teller.transfer \
            --studio "$LUCID_HELPER_DIR/${1##*.}-helper.json" >proof.log 2>&1 || code=$?
        cat proof.log
        test "$code" = 1
        grep -q 'COUNTEREXAMPLE update' proof.log
        grep -q 'helper | value + 8' proof.log
        grep -Ei 'call \| .*add_?Funds\(value\) \+ 1' proof.log
        grep -q 'write | .*credit(' proof.log
        cp "$root/$4" "$4"

        # Break only the second concrete implementation, leaving the
        # interface, caller, first implementation and ledger untouched.
        sed -i -E 's/[[:alnum:]_:.]*credit\(b\)/b + 9/' "$6"
        code=0
        "$LUCID" prove "$1" --compiler --impl "$5" --action Teller.transfer \
            --studio "$LUCID_HELPER_DIR/${1##*.}-dispatch.json" >proof.log 2>&1 || code=$?
        cat proof.log
        test "$code" = 1
        grep -q 'COUNTEREXAMPLE update' proof.log
        grep -q 'dispatch_teller 2' proof.log
        grep -q 'write | .*b + 9' proof.log
        cp "$root/$6" "$6"

        # Both references now point to the debit account. The second
        # store overwrites the first and Bob retains his previous balance.
        # This mutation makes destination unused. Keep all type checks,
        # relaxing only the unused-parameter lint in this disposable copy.
        if [ "${1##*.}" = ts ]; then
            sed -i 's/"noUnusedParameters": true/"noUnusedParameters": false/' web/lucid-trace/tsconfig.json
        fi
        sed -i '/payee .*destination/s/destination/source/' "$6"
        code=0
        "$LUCID" prove "$1" --compiler --impl "$5" --action Teller.transfer \
            --studio "$LUCID_HELPER_DIR/${1##*.}-alias.json" >proof.log 2>&1 || code=$?
        cat proof.log
        test "$code" = 1
        grep -q 'COUNTEREXAMPLE alias-update' proof.log
        grep -q 'dispatch_teller 2' proof.log
        grep -q 'misdirected | .*payee .*source' proof.log
        cp "$root/$6" "$6"
        if [ "${1##*.}" = ts ]; then
            cp "$root/web/lucid-trace/tsconfig.json" web/lucid-trace/tsconfig.json
        fi

        # A presence check accepts a different object at the same key.
        # Retain the variable use so the mutant still type-checks.
        for fault in reopen dynamic; do
            if [ "$fault" = reopen ]; then
                case "${1##*.}" in
                    rs) sed -i '/if !old_target/c\        if old_target.is_none() {' "$1" ;;
                    go) sed -i 's/oldTarget != target/oldTarget == nil/' "$1" ;;
                    ts) sed -i 's/oldTarget !== target/oldTarget === undefined/' "$1" ;;
                    kt) sed -i 's/oldTarget !== target/oldTarget == null/' "$1" ;;
                    java) sed -i 's/oldTarget != target/oldTarget == null/' "$1" ;;
                esac
                label=dynamic-reopen
            else
                sed -i '/target.balance.*+.*amount/s/+/-/' "$1"
                label=dynamic-transfer
            fi
            code=0
            "$LUCID" prove "$1" --compiler --impl "$5" --action Teller.transfer \
                --studio "$LUCID_HELPER_DIR/${1##*.}-$fault.json" >proof.log 2>&1 || code=$?
            cat proof.log
            test "$code" = 1
            grep -q "COUNTEREXAMPLE $label " proof.log
            if [ "$fault" = reopen ]; then
                grep -q 'presence-only |' proof.log
                grep -q 'expected_accepted 0' proof.log
                grep -q 'actual_accepted 1' proof.log
            fi
            cp "$root/$1" "$1"
        done

        # Each mutation changes a different feasible teller path. Restore
        # the input before the next compiler invocation.
        for fault in lookup reassign; do
            case "$fault" in
                lookup)
                    sed -i -E '/second .*accounts/s/3 *- *teller/1/' "$1"
                    actor=1
                    site='second .*accounts'
                    ;;
                reassign)
                    sed -i 's/destination = first/destination = source/' "$1"
                    actor=2
                    site='destination = source'
                    ;;
            esac
            code=0
            "$LUCID" prove "$1" --compiler --impl "$5" --action Teller.transfer \
                --studio "$LUCID_HELPER_DIR/${1##*.}-$fault.json" >proof.log 2>&1 || code=$?
            cat proof.log
            test "$code" = 1
            grep -q 'COUNTEREXAMPLE alias-update' proof.log
            grep -q "dispatch_teller $actor" proof.log
            grep -q "route | .*$site" proof.log
            cp "$root/$1" "$1"
        done

        # The mutation must type-check in each host language. Only touch
        # the method body, leaving the original two balances intact.
        for fault in open close; do
            case "$fault" in
                open) sed -i -E '/open_?[aA]ccount/,/close_?[aA]ccount/s/0/9/g' "$7" ;;
                close) sed -i -E '/(remove|delete)\(/s/id/1/g' "$7" ;;
            esac
            code=0
            "$LUCID" prove "$1" --compiler --impl "$5" --action Teller.transfer \
                --studio "$LUCID_HELPER_DIR/${1##*.}-$fault.json" >proof.log 2>&1 || code=$?
            cat proof.log
            test "$code" = 1
            grep -q "COUNTEREXAMPLE account-$fault " proof.log
            if [ "$fault" = open ]; then
                grep -q 'actual_balance 9' proof.log
            else
                grep -q 'actual_present 1' proof.log
            fi
            cp "$root/$7" "$7"
        done
    fi
}
check crates/lucid-trace/tests/bank.rs crates/lucid-trace/tests/bank/racy.rs Racy crates/lucid-trace/tests/bank/ledger.rs Locked crates/lucid-trace/tests/bank/reverse.rs crates/lucid-trace/tests/bank/accounts.rs
check libs/go/examples/bank/bank.go libs/go/examples/bank/racy.go Racy libs/go/examples/bank/ledger.go Locked libs/go/examples/bank/reverse.go libs/go/examples/bank/accounts.go
check web/lucid-trace/examples/bank.ts web/lucid-trace/examples/racy-bank.ts RacyBank web/lucid-trace/examples/bank-ledger.ts SafeBank web/lucid-trace/examples/reverse-posting.ts web/lucid-trace/examples/accounts.ts
check libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/RacyBank.kt RacyBank libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Ledger.kt LockedBank libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/ReversePosting.kt libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Accounts.kt
check libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java libs/jvm/examples/bank-kotlin/src/test/java/bank/RacyJavaBank.java RacyJavaBank libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaLedger.java JavaBank libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaReversePosting.java libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBook.java

# A name-only lookup would either reject this overload or select a decoy.
java="$jvm/src/test/java/bank"
sed -i '/final class RacyJavaBank extends/a\  public boolean transfer(String teller) { return false; }' "$java/RacyJavaBank.java"
"$LUCID" instrument "$java/JavaBankTest.java" --impl RacyJavaBank --action Teller.transfer --check
sed -i '/final class RacyJavaBank extends/i class Decoy { public boolean transfer(int teller) { return false; } }' "$java/RacyJavaBank.java"
code=0
"$LUCID" resolve "$java/JavaBankTest.java" --impl Decoy --action Teller.transfer || code=$?
test "$code" = 2
