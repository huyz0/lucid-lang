#!/bin/sh
# Runs the code of the practical cases in the languages given (default: all).
# Each test must pass, and must fail once the code is broken as the pages say.
# QEDO names the qedo command.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
export QEDO="${QEDO:-qedo}"
work=$(mktemp -d)
source=
# Also puts back the source, in case the script stops while the code is broken.
clean() {
    if [ -f "$work/source" ]; then cp "$work/source" "$source"; fi
    rm -rf "$work"
}
trap clean EXIT
trap 'exit 130' INT TERM

# $1: test file, $2: sed script that breaks it, $3: what the failure must say,
# then the test command.
try() {
    source=$1 change=$2 failure=$3
    shift 3
    if ! "$@" >"$work/out" 2>&1; then
        cat "$work/out"
        echo "$source must pass"
        exit 1
    fi
    cp "$source" "$work/source"
    sed "$change" "$work/source" >"$source"
    if cmp -s "$source" "$work/source"; then echo "Nothing changed in $source"; exit 1; fi
    if "$@" >"$work/out" 2>&1 || ! grep -q "$failure" "$work/out"; then
        cat "$work/out"
        echo "$source must fail when broken: $failure"
        exit 1
    fi
    cp "$work/source" "$source"
    rm "$work/source"
}

# Looks whether the robot is paid before the checkpoint, not after it.
# $1: test file, $2: the line that looks, then the test command.
click() {
    file=$1 look=$2
    shift 2
    try "$file" "/seen :*= /d; s/.*heckpoint(click)/$look &/" \
        "4 of 6 orders fail" "$@"
}

# Writes the tag without comparing. $1: test file, then the test command.
price() {
    file=$1
    shift
    try "$file" 's/[a-z.]*tag < version/true/' "3 of 20 orders fail" "$@"
}

# Counts the admins before the checkpoint, not after it.
# $1: test file, $2: the line that counts, then the test command.
admin() {
    file=$1 look=$2
    shift 2
    try "$file" "/enough :*= /d; s/.*heckpoint(admin)/$look &/" \
        "4 of 6 orders fail" "$@"
}

# Saves without comparing the versions. $1: test file, then the test command.
page() {
    file=$1
    shift
    try "$file" 's/seen !==* [a-z.]*version/false/' "12 of 20 orders fail" "$@"
}

# Takes the order, also after a cancel. $1: test file, then the test command.
pizza() {
    file=$1
    shift
    try "$file" 's/[a-z.*]*order ===* [":.A-Za-z]*Unknown"*/true/' \
        "45 of 90 orders fail" "$@"
}

# Writes the report without comparing. $1: test file, then the test command.
report() {
    file=$1
    shift
    try "$file" 's/mine >= [a-z.]*report/true/' "30 of 380 orders fail" "$@"
}

# Sells the seat without looking. $1: test file, then the test command.
seat() {
    file=$1
    shift
    try "$file" 's/\(mine :*=\) .*== guest/\1 true/' "644 of 990 orders fail" "$@"
}

# Reads from the copy, however old it is. $1: test file, then the test command.
photo() {
    file=$1
    shift
    try "$file" 's/[a-z.]*copy >= saved/true/' "12 of 15 orders fail" "$@"
}

# Stops without the wait, and then stops without waiting for the last answer.
# $1: test file, $2: sed script that cuts off the slow request, $3: what
# follows the name of a failed check, then the test command.
restart() {
    file=$1 cut=$2 failed=$3
    shift 3
    try "$file" '/The load balancer notices/d' "lost requests$failed" "$@"
    try "$file" "$cut" "the slow request$failed" "$@"
}

for language in ${*:-go rust typescript java kotlin}; do
    cd "$here/$language"
    for model in *.qed; do
        # Some models are only for one language.
        [ ! -f "../go/$model" ] || cmp "$model" "../go/$model"
        "$QEDO" check "$model" >"$work/out" || { cat "$work/out"; exit 1; }
    done
    case $language in
    go)
        click click_test.go 'seen := b.paid;' go test -run DoubleClick .
        price price_test.go go test -run OldPrice .
        admin admin_test.go 'enough := len(t.admins) > 1;' go test -run LastAdmin .
        page page_test.go go test -run SharedPage .
        pizza pizza_test.go go test -run PizzaOrder .
        report report_test.go go test -run DayReport .
        seat seat_test.go go test -run OneSeat .
        photo photo_test.go go test -run NewPhoto .
        restart restart_test.go 's/s.http.Config.Shutdown/s.http.CloseClientConnections(); &/' \
            ': ' go test -run Restart .
        ;;
    rust)
        click tests/click.rs 'let seen = self.account.lock().unwrap().paid;' \
            cargo test --test click
        price tests/price.rs cargo test --test price
        admin tests/admin.rs 'let enough = self.admins.lock().unwrap().len() > 1;' \
            cargo test --test admin
        page tests/page.rs cargo test --test page
        pizza tests/pizza.rs cargo test --test pizza
        report tests/report.rs cargo test --test report
        seat tests/seat.rs cargo test --test seat
        photo tests/photo.rs cargo test --test photo
        restart tests/restart.rs 's/let _ = write!(guest/if self.closed.load(SeqCst) { return; } &/' \
            '$' cargo test --test restart
        ;;
    typescript)
        [ -d node_modules ] || npm install --no-package-lock
        click click.test.ts 'const seen = this.paid;' npx vitest run click.test.ts
        price price.test.ts npx vitest run price.test.ts
        try search.test.ts '/if (mine /d' "4 of 6 orders fail" npx vitest run search.test.ts
        admin admin.test.ts 'const enough = this.admins.length > 1;' \
            npx vitest run admin.test.ts
        page page.test.ts npx vitest run page.test.ts
        try chat.test.ts 's/[.]*this.shown, //' "14 of 35 orders fail" npx vitest run chat.test.ts
        pizza pizza.test.ts npx vitest run pizza.test.ts
        report report.test.ts npx vitest run report.test.ts
        seat seat.test.ts npx vitest run seat.test.ts
        photo photo.test.ts npx vitest run photo.test.ts
        restart restart.test.ts 's/this.http.close(done)/{ &; this.http.closeAllConnections(); }/' \
            ': ' npx vitest run restart.test.ts
        ;;
    java)
        click src/test/java/ClickTest.java 'boolean seen = paid;' gradle test --tests ClickTest
        price src/test/java/PriceTest.java gradle test --tests PriceTest
        admin src/test/java/AdminTest.java 'boolean enough = admins.size() > 1;' \
            gradle test --tests AdminTest
        page src/test/java/PageTest.java gradle test --tests PageTest
        pizza src/test/java/PizzaTest.java gradle test --tests PizzaTest
        report src/test/java/ReportTest.java gradle test --tests ReportTest
        seat src/test/java/SeatTest.java gradle test --tests SeatTest
        photo src/test/java/PhotoTest.java gradle test --tests PhotoTest
        restart src/test/java/RestartTest.java 's/http.stop(10)/http.stop(0)/' ' ==>' \
            gradle test --tests RestartTest
        ;;
    kotlin)
        click src/test/kotlin/ClickTest.kt 'val seen = paid;' gradle test --tests ClickTest
        price src/test/kotlin/PriceTest.kt gradle test --tests PriceTest
        admin src/test/kotlin/AdminTest.kt 'val enough = admins.size > 1;' \
            gradle test --tests AdminTest
        page src/test/kotlin/PageTest.kt gradle test --tests PageTest
        pizza src/test/kotlin/PizzaTest.kt gradle test --tests PizzaTest
        report src/test/kotlin/ReportTest.kt gradle test --tests ReportTest
        seat src/test/kotlin/SeatTest.kt gradle test --tests SeatTest
        photo src/test/kotlin/PhotoTest.kt gradle test --tests PhotoTest
        restart src/test/kotlin/RestartTest.kt 's/http.stop(10)/http.stop(0)/' ' ==>' \
            gradle test --tests RestartTest
        ;;
    esac
    echo "$language: passes, and fails when broken"
done
