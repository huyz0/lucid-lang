#!/bin/sh
# Does what the lessons under "Connect your code" say, in the languages given
# (default: all). The jar must pass, and must fail once it is broken. QEDO names
# the qedo command. The proofs need Z3.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
qedo=${QEDO:-qedo}
work=$(mktemp -d)
source=
# Also puts back the source, in case the script stops while the jar is broken.
clean() {
    if [ -f "$work/source" ]; then cp "$work/source" "$source"; fi
    rm -rf "$work"
}
trap clean EXIT
trap 'exit 130' INT TERM

# Runs the rest of the arguments. $1: the exit code it must have, $2: a pattern
# that its output must have, $3: what to say if not.
expect() {
    code=$1 pattern=$2 message=$3
    shift 3
    status=0
    "$@" >"$work/out" 2>&1 || status=$?
    if [ $status != "$code" ] || ! grep -q "$pattern" "$work/out"; then
        cat "$work/out"
        echo "$message"
        exit 1
    fi
}

# Runs the rest of the arguments while the sed script $2 has changed the file $1.
broken() {
    source=$1
    cp "$source" "$work/source"
    sed "$2" "$work/source" >"$source"
    if cmp -s "$source" "$work/source"; then echo "Nothing changed in $source" >&2; exit 1; fi
    shift 2
    "$@"
    cp "$work/source" "$source"
    rm "$work/source"
}

# Generated tests. $1: source file, $2: sed script that breaks it, $3: adapter,
# $4: cases, then the test command.
try() {
    source=$1 change=$2 adapter=$3 cases=$4
    shift 4
    mkdir -p "$(dirname "$adapter")" "$(dirname "$cases")"
    "$qedo" check cookie-jar.qed >"$work/out" || { cat "$work/out"; exit 1; }
    "$qedo" bind cookie-jar.qed -o "$adapter"
    "$qedo" tests --negative cookie-jar.qed -o "$cases"
    # Both files are new, so --check finds nothing to complain about.
    set -- "$qedo" tests --negative cookie-jar.qed -o "$cases" --bind "$adapter" --check -- "$@"
    expect 0 "^6 of 6 tests in .*tests.json ran and passed" "All six tests must pass" "$@"
    broken "$source" "$change" \
        expect 1 "accepted disabled action" "The broken jar must fail" "$@"
}

# The log of the party. $1: source file, $2: sed script that breaks it, then the
# command that runs it.
party() {
    source=$1 change=$2
    shift 2
    "$@" >"$work/party.log"
    expect 0 "the run conforms (5 events)" "The party must follow the model" \
        "$qedo" verify --complete cookie-jar.qed "$work/party.log"
    broken "$source" "$change" "$@" >"$work/party.log"
    expect 1 "the log has 2" "The party without a lock must fail" \
        "$qedo" verify cookie-jar.qed "$work/party.log"
}

# Every order of two calls. $1: test file, $2: sed script that lets a kid look
# into the jar too early, then the test command.
race() {
    source=$1 change=$2
    shift 2
    expect 0 "" "The jar must pass in every order" "$@"
    broken "$source" "$change" expect 1 "4 of 6 orders fail" "The race must be found" "$@"
}

# The proof. $1: source file, $2: sed script that sends kid 7 away.
prove() {
    proof 0 "^PROVED Jar Kid.take" "The jar must be proved"
    broken "$1" "$2" proof 1 "arg_.*kid 7" "The proof must find kid 7"
}
proof() {
    # Kotlin is read from its class files.
    if [ "$language" = kotlin ]; then gradle -q classes; fi
    expect "$1" "$2" "$3" "$qedo" prove cookie-jar.qed --lower --action Kid.take
}

for language in ${*:-go rust typescript java kotlin}; do
    cd "$here/$language"
    case $language in
    go)
        no_check='/if j.cookies == 0/,/}/d'
        try jar.go "$no_check" binding_test.go tests.json go test .
        party party/main.go '/j.lock./d' go run ./party
        race race_test.go '/seen := j.cookies/d; s/.*Checkpoint/seen := j.cookies; &/' \
            go test -run TwoKids .
        prove jar.go 's/if j.cookies == 0/if kid == 7 { return false }; &/'
        ;;
    rust)
        no_check='/if self.cookies == 0/,/}/d'
        try src/lib.rs "$no_check" tests/generated/binding.rs tests/generated/tests.json cargo test
        party examples/party.rs \
            's/^        reach_in();/drop(jar); reach_in(); let mut jar = self.count.lock().unwrap();/' \
            cargo run -q --example party
        race tests/race.rs \
            '/let seen =/d; s/.*checkpoint/let seen = self.count.lock().unwrap().cookies; &/' \
            sh -c 'cargo test --test race || exit 1'
        prove src/lib.rs 's/if self.cookies == 0/if _kid == 7 { return false; } &/'
        ;;
    typescript)
        [ -d node_modules ] || npm install --no-package-lock
        no_check='/if (this.cookies === 0)/d'
        try jar.ts "$no_check" binding.ts tests.json npx vitest run
        party party.ts '/await reachIn/d; s/const seen = .*/& await reachIn();/' node party.ts
        race race.test.ts '/const seen =/d; s/.*checkpoint/const seen = this.cookies; &/' \
            npx vitest run race.test.ts
        prove jar.ts 's/if (this.cookies === 0)/if (kid === 7) return false; &/'
        ;;
    java)
        no_check='/if (cookies == 0)/d'
        try src/main/java/Jar.java "$no_check" \
            src/test/java/JavaJarBinding.java src/test/resources/tests.json gradle test --rerun
        party src/main/java/Party.java 's/synchronized //' gradle -q run
        race src/test/java/RaceTest.java \
            '/int seen =/d; s/.*checkpoint/int seen = cookies; &/' gradle test --tests RaceTest
        prove src/main/java/Jar.java 's/if (cookies == 0)/if (kid == 7) return false; &/'
        ;;
    kotlin)
        no_check='/if (cookies == 0)/d'
        try src/main/kotlin/Jar.kt "$no_check" \
            src/test/kotlin/KotlinJarBinding.kt src/test/resources/tests.json gradle test --rerun
        party src/main/kotlin/Party.kt '/@Synchronized/d' gradle -q run
        race src/test/kotlin/RaceTest.kt \
            '/val seen =/d; s/.*checkpoint/val seen = cookies; &/' gradle test --tests RaceTest
        prove src/main/kotlin/Jar.kt 's/if (cookies == 0)/if (kid == 7) return false; &/'
        ;;
    esac
    echo "$language: passes, and fails when broken"
done
