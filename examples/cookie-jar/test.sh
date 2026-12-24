#!/bin/sh
# Does what the lessons "Bind your code" and "Generate tests" say, in the
# languages given (default: all). The jar must pass, and must fail once it
# hands out cookies that it does not have. QEDO names the qedo command.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
qedo=${QEDO:-qedo}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

make() { # language, adapter file, tests file
    cd "$here/$1"
    mkdir -p "$(dirname "$2")"
    rm -f "$2"
    "$qedo" check cookie-jar.qed >"$work/out" || { cat "$work/out"; exit 1; }
    "$qedo" bind cookie-jar.qed -o "$2"
    "$qedo" tests --negative cookie-jar.qed -o "$3"
}

try() { # source file, a sed command that removes the check for an empty jar, test command
    source=$1 break=$2
    shift 2
    "$@" >"$work/out" 2>&1 || { cat "$work/out"; echo "The jar must pass"; exit 1; }
    cp "$source" "$work/source"
    sed "$break" "$work/source" >"$source"
    if cmp -s "$source" "$work/source"; then echo "Nothing changed in $source"; exit 1; fi
    if "$@" >"$work/out" 2>&1; then failed=no; else failed=yes; fi
    cp "$work/source" "$source"
    if [ $failed = no ] || ! grep -q "accepted disabled action" "$work/out"; then
        cat "$work/out"
        echo "The broken jar must fail"
        exit 1
    fi
}

for language in ${*:-go rust typescript java kotlin}; do
    case $language in
    go)
        make go binding_test.go tests.json
        try jar.go '/if j.cookies == 0/,/}/d' go test .
        ;;
    rust)
        make rust tests/generated/binding.rs tests/generated/tests.json
        try src/lib.rs '/if self.cookies == 0/,/}/d' cargo test
        ;;
    typescript)
        make typescript binding.ts tests.json
        [ -d node_modules ] || npm install --no-package-lock
        try jar.ts '/if (this.cookies === 0)/d' npx vitest run
        ;;
    java)
        make java src/test/java/JavaJarBinding.java tests.json
        try src/main/java/Jar.java '/if (cookies == 0)/d' gradle test
        ;;
    kotlin)
        make kotlin src/test/kotlin/KotlinJarBinding.kt tests.json
        try src/main/kotlin/Jar.kt '/if (cookies == 0)/d' gradle test
        ;;
    *)
        echo "Unknown language $language"
        exit 2
        ;;
    esac
    echo "$language: passes, and fails when broken"
done
