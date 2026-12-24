#!/bin/sh
# Does what the lessons "Bind your code" and "Generate tests" say, in the
# languages given (default: all). The jar must pass, and must fail once it
# hands out cookies that it does not have. QEDO names the qedo command.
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

try() { # source file, pattern of the check for an empty jar, adapter, cases, test command
    source=$1 guard=$2 adapter=$3 cases=$4
    shift 4
    mkdir -p "$(dirname "$adapter")" "$(dirname "$cases")"
    "$qedo" check cookie-jar.qed >"$work/out" || { cat "$work/out"; exit 1; }
    "$qedo" bind cookie-jar.qed -o "$adapter"
    "$qedo" tests --negative cookie-jar.qed -o "$cases"
    # Both files are new, so --check finds nothing to complain about.
    set -- "$qedo" tests --negative cookie-jar.qed -o "$cases" --bind "$adapter" --check -- "$@"
    "$@" >"$work/out" 2>&1 || { cat "$work/out"; echo "The jar must pass"; exit 1; }
    grep -q "^6 of 6 tests in .*tests.json ran and passed" "$work/out" || {
        cat "$work/out"
        echo "All six tests must run"
        exit 1
    }

    cp "$source" "$work/source"
    sed "$guard" "$work/source" >"$source"
    if cmp -s "$source" "$work/source"; then echo "Nothing changed in $source"; exit 1; fi
    status=0
    "$@" >"$work/out" 2>&1 || status=$?
    cp "$work/source" "$source"
    rm "$work/source"
    if [ $status != 1 ] || ! grep -q "accepted disabled action" "$work/out"; then
        cat "$work/out"
        echo "The broken jar must fail"
        exit 1
    fi
}

for language in ${*:-go rust typescript java kotlin}; do
    cd "$here/$language"
    case $language in
    go)
        try jar.go '/if j.cookies == 0/,/}/d' binding_test.go tests.json go test .
        ;;
    rust)
        try src/lib.rs '/if self.cookies == 0/,/}/d' \
            tests/generated/binding.rs tests/generated/tests.json cargo test
        ;;
    typescript)
        [ -d node_modules ] || npm install --no-package-lock
        try jar.ts '/if (this.cookies === 0)/d' binding.ts tests.json npx vitest run
        ;;
    java)
        try src/main/java/Jar.java '/if (cookies == 0)/d' \
            src/test/java/JavaJarBinding.java src/test/resources/tests.json gradle test --rerun
        ;;
    kotlin)
        try src/main/kotlin/Jar.kt '/if (cookies == 0)/d' \
            src/test/kotlin/KotlinJarBinding.kt src/test/resources/tests.json gradle test --rerun
        ;;
    esac
    echo "$language: passes, and fails when broken"
done
