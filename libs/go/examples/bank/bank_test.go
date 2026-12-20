package bank

import (
	"encoding/json"
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"testing"

	lucid "github.com/huyz0/lucid-lang/libs/go"
)

// The model, and the lucid command named by LUCID (CI builds it first).
const model = "../../../../examples/bank.lucid"

func lucidCmd(t *testing.T) string {
	bin := os.Getenv("LUCID")
	if bin == "" {
		t.Skip("set LUCID to the lucid command to run the bank example")
	}
	return bin
}

func quiet() *lucid.Tracer { return lucid.NewTracer(lucid.SinkFunc(func(json.RawMessage) {})) }

type adapter struct{ bank Bank }

func (a adapter) Reset(init lucid.Step) {
	a.bank.Set(int(init.State["alice"].(float64)), int(init.State["bob"].(float64)))
}

func (a adapter) Run(step lucid.Step) error {
	if !a.bank.Transfer(step.IntID()) {
		return errors.New("transfer refused")
	}
	return nil
}

func (a adapter) Observe() map[string]any {
	alice, bob := a.bank.Balances()
	return map[string]any{"alice": alice, "bob": bob}
}

func tests(t *testing.T) *lucid.TestFile {
	out, err := exec.Command(lucidCmd(t), "tests", model).Output()
	if err != nil {
		t.Fatal(err)
	}
	f, err := lucid.ParseTests(out)
	if err != nil {
		t.Fatal(err)
	}
	return f
}

func TestGeneratedTestsPassTheLockedBank(t *testing.T) {
	lucid.ForEach(t, tests(t), func() lucid.Adapter { return adapter{NewLocked(quiet())} }, lucid.Options{})
}

func TestGeneratedTestsFindTheStrictBank(t *testing.T) {
	r := lucid.Run(tests(t), func() lucid.Adapter { return adapter{Strict{NewLocked(quiet())}} }, lucid.Options{})
	want := "✗ test 1: step 3 (Teller[1] transfer): the code refused it: transfer refused"
	if !strings.Contains(r.Summary(), want) {
		t.Fatal(r.Summary())
	}
}

// concurrentRun runs two tellers until Alice is empty, then checks the log
// with `lucid verify`.
func concurrentRun(t *testing.T, make func(*lucid.Tracer) Bank) (int, string) {
	bin := lucidCmd(t)
	log := &lucid.Memory{}
	bank := make(lucid.NewTracer(log))
	var start, done sync.WaitGroup
	start.Add(1)
	for teller := 1; teller <= 2; teller++ {
		done.Add(1)
		go func() {
			defer done.Done()
			start.Wait()
			for bank.Transfer(teller) {
			}
		}()
	}
	start.Done()
	done.Wait()
	path := filepath.Join(t.TempDir(), "run.log")
	if err := os.WriteFile(path, []byte(log.Lines()), 0o600); err != nil {
		t.Fatal(err)
	}
	out, err := exec.Command(bin, "verify", model, path).Output()
	var exit *exec.ExitError
	if errors.As(err, &exit) {
		return exit.ExitCode(), string(out)
	}
	if err != nil {
		t.Fatal(err)
	}
	return 0, string(out)
}

func TestTraceCheckingPassesTheLockedBank(t *testing.T) {
	code, out := concurrentRun(t, func(tr *lucid.Tracer) Bank { return NewLocked(tr) })
	if code != 0 || !strings.Contains(out, "✓ the run conforms (3 events)") {
		t.Fatal(code, out)
	}
}

func TestTraceCheckingFindsTheLostUpdate(t *testing.T) {
	code, out := concurrentRun(t, func(tr *lucid.Tracer) Bank { return NewRacy(tr) })
	if code != 1 || !strings.Contains(out, "the model has alice = 10, the log has 20") {
		t.Fatal(code, out)
	}
}
