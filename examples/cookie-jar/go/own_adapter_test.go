package jar

import (
	"fmt"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

type ownAdapter struct{ jar *Jar }

// Reset fills the jar as the first step of the test says.
func (a ownAdapter) Reset(first qedo.Step) {
	a.jar.cookies = int(first.State["cookies"].(float64))
	a.jar.eaten = int(first.State["eaten"].(float64))
}

// Run lets a kid take a cookie, and compares the answer with the one that the test wants.
func (a ownAdapter) Run(step qedo.Step) error {
	if step.Step != "take" {
		return fmt.Errorf("the jar has no step %s", step.Step)
	}
	got := a.jar.Take(step.IntID())
	if want := !step.Refuse; got != want {
		return fmt.Errorf("the jar said %v, the model says %v", got, want)
	}
	return nil
}

// Observe looks into the jar.
func (a ownAdapter) Observe() map[string]any {
	return map[string]any{"cookies": a.jar.cookies, "eaten": a.jar.eaten}
}

func TestOwnAdapter(t *testing.T) {
	file, err := qedo.LoadTests("tests.json")
	if err != nil {
		t.Fatal(err)
	}
	newJar := func() qedo.Adapter { return ownAdapter{&Jar{}} }
	qedo.ForEach(t, file, newJar, qedo.Options{})
}
