package bank

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

// The model, and the qedo command named by QEDO (CI builds it first).
const model = "bank.go"

func qedoCmd(t *testing.T) string {
	bin := os.Getenv("QEDO")
	if bin == "" {
		t.Skip("set QEDO to the qedo command to run the bank example")
	}
	return bin
}

func quiet() *qedo.Tracer { return qedo.NewTracer(qedo.SinkFunc(func(json.RawMessage) {})) }

type permissive struct{ *Locked }

func (b permissive) Transfer(teller int) bool {
	b.Locked.Transfer(teller)
	return true
}

func TestDisabledTransfer(t *testing.T) {
	r := qedo.Run(tests(t), func() qedo.Adapter {
		return BankBinding{permissive{NewLocked(quiet())}}
	}, qedo.Options{})
	if !strings.Contains(r.Summary(), "accepted disabled action") {
		t.Fatal(r.Summary())
	}
}

func tests(t *testing.T) *qedo.TestFile {
	out, err := exec.Command(qedoCmd(t), "tests", "--negative", model).Output()
	if err != nil {
		t.Fatal(err)
	}
	f, err := qedo.ParseTests(out)
	if err != nil {
		t.Fatal(err)
	}
	return f
}

func TestGeneratedTestsPassTheLockedBank(t *testing.T) {
	qedo.ForEach(t, tests(t), func() qedo.Adapter { return BankBinding{NewLocked(quiet())} }, qedo.Options{})
}

func TestGeneratedTestsFindTheStrictBank(t *testing.T) {
	r := qedo.Run(tests(t), func() qedo.Adapter { return BankBinding{Strict{NewLocked(quiet())}} }, qedo.Options{})
	want := "✗ test 1: step 3 (Teller[1] transfer): the code refused it: refused enabled action"
	if !strings.Contains(r.Summary(), want) {
		t.Fatal(r.Summary())
	}
}

// both is two tellers who transfer at the same time.
func both(newBank func(*qedo.Tracer) Bank) func(*qedo.Tracer) qedo.System {
	return func(tr *qedo.Tracer) qedo.System {
		b := newBank(tr)
		return qedo.System{
			Calls: []qedo.Call{
				qedo.OneStep("Teller 1", func() bool { return b.Transfer(1) }),
				qedo.OneStep("Teller 2", func() bool { return b.Transfer(2) }),
			},
			State: func() map[string]any {
				alice, bob := b.Balances()
				return map[string]any{"alice": alice, "bob": bob}
			},
		}
	}
}

func TestNoOrderLosesATransfer(t *testing.T) {
	qedoCmd(t)
	qedo.Explore(t, model, both(func(tr *qedo.Tracer) Bank { return NewLocked(tr) }), qedo.ExploreOptions{})
}

// failure keeps what a test that should fail says.
type failure struct {
	testing.TB
	text string
}

func (f *failure) Fatal(args ...any) { f.text = fmt.Sprint(args...) }
func (f *failure) Log(...any)        {}

func TestExploreFindsTheLostUpdate(t *testing.T) {
	qedoCmd(t)
	f := &failure{TB: t}
	qedo.Explore(f, model, both(func(tr *qedo.Tracer) Bank { return NewRacy(tr) }), qedo.ExploreOptions{})
	for _, want := range []string{"4 of 6 orders do not follow the model", "In the order 1,2,2,1", "  1 is Teller 1\n", "the log has 20"} {
		if !strings.Contains(f.text, want) {
			t.Errorf("no %q in %s", want, f.text)
		}
	}
	t.Log(f.text)
}

func TestExploreAndReplay(t *testing.T) {
	bin := qedoCmd(t)
	data, err := exec.Command(bin, "schedules", model, "--action", "Teller.transfer").Output()
	if err != nil {
		t.Fatal(err)
	}
	plans := strings.Fields(string(data))
	if len(plans) != 6 {
		t.Fatal(plans)
	}
	replay := func(plan string, buggy bool) string {
		t.Helper()
		log, err := qedo.Replay(plan, func(tr *qedo.Tracer) func(int) bool {
			if buggy {
				return NewRacy(tr).Transfer
			}
			return NewLocked(tr).Transfer
		})
		if err != nil {
			t.Fatal(err)
		}
		return log
	}
	path := filepath.Join(t.TempDir(), "run.log")
	failures := map[string]string{}
	for _, plan := range plans {
		for _, buggy := range []bool{false, true} {
			log := replay(plan, buggy)
			if err := os.WriteFile(path, []byte(log), 0600); err != nil {
				t.Fatal(err)
			}
			out, err := exec.Command(bin, "verify", model, path).CombinedOutput()
			if err == nil {
				if !strings.Contains(string(out), "conforms (2 events)") {
					t.Fatal(string(out))
				}
				continue
			}
			var exit *exec.ExitError
			if !buggy || !errors.As(err, &exit) || exit.ExitCode() != 1 || !strings.Contains(string(out), "the model has alice = 10, the log has 20") {
				t.Fatal(plan, err, string(out))
			}
			t.Logf("lost update on %s", plan)
			failures[plan] = log
		}
	}
	if len(failures) != 4 {
		t.Fatal(failures)
	}
	if dir := os.Getenv("QEDO_REPLAY_DIR"); dir != "" {
		for _, plan := range plans {
			if log, ok := failures[plan]; ok {
				f, err := os.OpenFile(filepath.Join(dir, "go.log"), os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
				if err != nil {
					t.Fatal(err)
				}
				_, err = f.WriteString(log)
				if closeErr := f.Close(); err != nil || closeErr != nil {
					t.Fatal(err, closeErr)
				}
				break
			}
		}
	}
	for plan, log := range failures {
		if replay(plan, true) != log {
			t.Fatal("unstable replay", plan)
		}
	}
}

func TestAccountLifecycle(t *testing.T) {
	b := NewLocked(quiet())
	if b.CloseAccount(2) || b.OpenAccount(-1) || !b.OpenAccount(17) || !b.OpenAccount(42) || b.OpenAccount(17) || !b.Transfer(2) {
		t.Fatal("invalid open or transfer result")
	}
	old := b.book.accounts[17]
	old.balance = 5
	if b.CloseAccount(17) || b.OpenAccount(17) || b.book.accounts[17] != old {
		t.Fatal("lost funded account")
	}
	old.balance = 0
	if !b.CloseAccount(17) || b.CloseAccount(17) || b.book.accounts[17] != nil || !b.OpenAccount(17) {
		t.Fatal("invalid close or reopen")
	}
	old.balance = 99
	if b.book.accounts[17].balance != 0 || !b.CloseAccount(42) || !b.Transfer(1) {
		t.Fatal("stale reference or wrong deletion")
	}
	if a, c := b.Balances(); a != 10 || c != 20 {
		t.Fatal(a, c)
	}
}

func TestDynamicTransfers(t *testing.T) {
	b := NewLocked(quiet())
	if !b.OpenAccount(17) || !b.OpenAccount(42) || !b.TransferBetween(1, 1, 17, 20) || !b.TransferBetween(2, 17, 42, 7) {
		t.Fatal("failed to transfer between dynamic accounts")
	}
	if b.TransferBetween(1, 17, 17, 1) || b.TransferBetween(1, 17, 42, 14) || b.TransferBetween(1, 17, 42, -1) || b.TransferBetween(1, 17, 99, 1) || b.CloseAccount(17) {
		t.Fatal("accepted invalid operation")
	}
	a, _ := b.BalanceOf(17)
	c, _ := b.BalanceOf(42)
	if a != 13 || c != 7 || !b.TransferBetween(1, 17, 42, 13) || !b.CloseAccount(17) {
		t.Fatal(a, c)
	}
	if _, live := b.BalanceOf(17); live {
		t.Fatal("still live")
	}
}

func TestMutateMapDuringTransfer(t *testing.T) {
	for _, change := range []string{"replace", "remove", "insert", "other", "spend"} {
		plan := "1,2,1"
		if change == "spend" {
			plan = "1,2,1,2"
		}
		_, err := qedo.Replay(plan, func(tr *qedo.Tracer) func(int) bool {
			b := NewLocked(tr)
			if change != "insert" {
				b.OpenAccount(42)
			}
			return func(id int) bool {
				if id == 2 {
					switch change {
					case "replace":
						return b.CloseAccount(42) && b.OpenAccount(42)
					case "remove":
						return b.CloseAccount(42)
					case "insert":
						return b.OpenAccount(42)
					case "other":
						return b.OpenAccount(99)
					default:
						if b.TransferBetween(2, 1, 42, 20) {
							return false
						}
						a, _ := b.BalanceOf(1)
						c, _ := b.BalanceOf(42)
						return a == 10 && c == 20
					}
				}
				ok := change == "other" || change == "spend"
				moved := b.TransferBetween(1, 1, 42, 20)
				a, _ := b.BalanceOf(1)
				c, live := b.BalanceOf(42)
				return moved == ok && live == (change != "remove") && ((ok && a == 10 && c == 20) || (!ok && a == 30 && c == 0))
			}
		})
		if err != nil {
			t.Fatal(change, err)
		}
	}
}
