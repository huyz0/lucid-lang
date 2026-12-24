package jar

import (
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

// Replays the cases that Qedo made from jar.qed on a new jar each. After a
// change of the model, run this in libs/go to renew both generated files:
//
//	qedo tests --negative examples/jar/jar.qed -o examples/jar/tests.json \
//	    --bind examples/jar/binding_test.go -- go test -count=1 ./examples/jar
func TestJarFollowsTheModel(t *testing.T) {
	file, err := qedo.LoadTests("tests.json")
	if err != nil {
		t.Fatal(err)
	}
	qedo.ForEach(t, file, func() qedo.Adapter { return CookiesBinding{&Jar{}} }, qedo.Options{})
}
