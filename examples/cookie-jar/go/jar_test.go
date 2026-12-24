package jar

import (
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

func TestJar(t *testing.T) {
	file, err := qedo.LoadTests("tests.json")
	if err != nil {
		t.Fatal(err)
	}
	newJar := func() qedo.Adapter { return JarBinding{&CookieJar{}} }
	qedo.ForEach(t, file, newJar, qedo.Options{})
}
