// Command lucid-lower-go prints one Go method, and the functions it calls, in
// the format described in design/flow-format.md.
//
//	lucid-lower-go bank.go Bank Transfer
package main

import (
	"encoding/json"
	"fmt"
	"go/constant"
	"go/token"
	"go/types"
	"os"
	"path/filepath"
	"strconv"
	"strings"

	"golang.org/x/tools/go/packages"
	"golang.org/x/tools/go/ssa"
	"golang.org/x/tools/go/ssa/ssautil"
)

type obj = map[string]any

type lowering struct {
	prog  *ssa.Program
	sizes types.Sizes
	done  map[string]obj
	todo  []*ssa.Function
}

func main() {
	if len(os.Args) != 4 {
		fail("usage: lucid-lower-go <file.go> <type> <method>")
	}
	out, err := lower(os.Args[1], os.Args[2], os.Args[3])
	if err != nil {
		fail(err)
	}
	if err := json.NewEncoder(os.Stdout).Encode(out); err != nil {
		fail(err)
	}
}

func fail(why any) {
	fmt.Fprintln(os.Stderr, why)
	os.Exit(1)
}

func lower(file, typ, method string) (obj, error) {
	pkgs, err := packages.Load(&packages.Config{Mode: packages.LoadAllSyntax, Dir: filepath.Dir(file)}, ".")
	if err != nil {
		return nil, err
	}
	if len(pkgs) != 1 || packages.PrintErrors(pkgs) > 0 {
		return nil, fmt.Errorf("cannot type check %s", filepath.Dir(file))
	}
	prog, _ := ssautil.AllPackages(pkgs, ssa.InstantiateGenerics)
	prog.Build()
	named, ok := pkgs[0].Types.Scope().Lookup(typ).(*types.TypeName)
	if !ok {
		return nil, fmt.Errorf("unknown type %s", typ)
	}
	shape, ok := named.Type().Underlying().(*types.Struct)
	if !ok {
		return nil, fmt.Errorf("%s is not a struct", typ)
	}
	fields := []string{}
	for i := range shape.NumFields() {
		fields = append(fields, shape.Field(i).Name())
	}
	if n, ok := named.Type().(*types.Named); ok && n.TypeParams().Len() > 0 {
		return nil, fmt.Errorf("%s is generic", typ)
	}
	entry := prog.LookupMethod(types.NewPointer(named.Type()), pkgs[0].Types, method)
	if entry == nil || entry.Synthetic != "" {
		return nil, fmt.Errorf("%s has no method %s with a pointer receiver", typ, method)
	}
	l := &lowering{prog: prog, sizes: pkgs[0].TypesSizes, done: map[string]obj{}}
	l.todo = append(l.todo, entry)
	for len(l.todo) > 0 {
		f := l.todo[0]
		l.todo = l.todo[1:]
		if l.done[f.String()] == nil {
			l.done[f.String()] = l.function(f)
		}
	}
	return obj{"lucid_flow": 1, "entry": entry.String(), "fields": fields, "functions": l.done}, nil
}

// typeName is the format's name for a type, or "" if values of it cannot be
// expressed.
func (l *lowering) typeName(t types.Type) string {
	switch u := t.Underlying().(type) {
	case *types.Basic:
		switch {
		case u.Info()&types.IsBoolean != 0:
			return "bool"
		case u.Info()&types.IsInteger != 0:
			prefix := "i"
			if u.Info()&types.IsUnsigned != 0 {
				prefix = "u"
			}
			return prefix + strconv.FormatInt(8*l.sizes.Sizeof(u), 10)
		case u.Kind() == types.UntypedNil || u.Kind() == types.UnsafePointer:
			return "ref"
		}
	case *types.Pointer, *types.Interface, *types.Map, *types.Slice, *types.Chan, *types.Signature:
		return "ref"
	}
	return ""
}

func isStruct(t types.Type) bool {
	_, ok := t.Underlying().(*types.Struct)
	return ok
}

type body struct {
	*lowering
	fn     *ssa.Function
	ops    []any
	line   int
	defers []*ssa.Defer
}

func (l *lowering) function(f *ssa.Function) obj {
	b := &body{lowering: l, fn: f}
	pos := l.prog.Fset.PositionFor(f.Pos(), false)
	params := []any{}
	for _, p := range f.Params {
		t := l.typeName(p.Type())
		if t == "" {
			t = "ref"
		}
		params = append(params, obj{"name": p.Name(), "type": t})
	}
	result := "other"
	if r := f.Signature.Results(); r.Len() == 1 {
		if types.Identical(r.At(0).Type(), types.Universe.Lookup("error").Type()) {
			result = "error"
		} else if l.typeName(r.At(0).Type()) == "bool" {
			result = "bool"
		}
	}
	// Edges into a block with phi nodes assign them first.
	blocks := make([]any, len(f.Blocks))
	for _, block := range f.Blocks {
		b.ops, b.line = []any{}, pos.Line
		for _, instr := range block.Instrs {
			if p := instr.Pos(); p.IsValid() {
				b.line = l.prog.Fset.PositionFor(p, false).Line
			}
			switch x := instr.(type) {
			case *ssa.Phi, *ssa.DebugRef:
			case *ssa.Jump:
				blocks = append(blocks, b.edge(block, 0))
				b.emit(obj{"op": "jump", "to-block": len(blocks) - 1})
			case *ssa.If:
				blocks = append(blocks, b.edge(block, 0), b.edge(block, 1))
				b.emit(obj{"op": "branch", "if": b.value(x.Cond), "then": len(blocks) - 2, "else": len(blocks) - 1})
			default:
				b.instr(instr)
			}
			if b.ended() {
				break
			}
		}
		blocks[block.Index] = b.ops
	}
	if len(blocks) == 0 {
		blocks = append(blocks, []any{obj{"op": "unsupported", "why": f.String() + " has no Go body"}})
	}
	return obj{"name": f.Name(), "file": pos.Filename, "line": max(pos.Line, 1), "params": params, "result": result, "blocks": blocks}
}

func (b *body) emit(op obj) {
	op["line"] = max(b.line, 1)
	b.ops = append(b.ops, op)
}

func (b *body) unsupported(why string) { b.emit(obj{"op": "unsupported", "why": why}) }

func (b *body) ended() bool {
	if len(b.ops) == 0 {
		return false
	}
	switch b.ops[len(b.ops)-1].(obj)["op"] {
	case "jump", "branch", "return", "fail", "unsupported":
		return true
	}
	return false
}

// edge assigns the phi nodes of a successor in parallel and jumps to it.
func (b *body) edge(from *ssa.BasicBlock, succ int) []any {
	to := from.Succs[succ]
	index := -1
	for i, p := range to.Preds {
		// Both sides of a branch can reach one block.
		if p == from {
			index = i
			if from.Succs[0] == to && succ == 1 {
				continue
			}
			break
		}
	}
	saved := b.ops
	b.ops = []any{}
	var phis []*ssa.Phi
	for _, instr := range to.Instrs {
		if phi, ok := instr.(*ssa.Phi); ok {
			phis = append(phis, phi)
			b.emit(obj{"op": "let", "to": phi.Name() + "'", "value": b.value(phi.Edges[index])})
		}
	}
	for _, phi := range phis {
		b.emit(obj{"op": "let", "to": phi.Name(), "value": phi.Name() + "'"})
	}
	b.emit(obj{"op": "jump", "to-block": to.Index})
	ops := b.ops
	b.ops = saved
	return ops
}

// value is an operand. Constants and globals that need an operation get one.
func (b *body) value(v ssa.Value) any {
	switch x := v.(type) {
	case *ssa.Const:
		if x.Value == nil {
			if b.typeName(x.Type()) == "ref" {
				return obj{"null": true}
			}
			break
		}
		switch x.Value.Kind() {
		case constant.Bool:
			return constant.BoolVal(x.Value)
		case constant.Int:
			return obj{"int": x.Value.ExactString()}
		}
	case *ssa.Global:
		name := "global " + x.Name()
		b.emit(obj{"op": "unknown", "type": "ref", "to": name})
		return name
	case *ssa.Function, *ssa.Builtin:
	default:
		return v.Name()
	}
	// Strings, floats and functions are opaque.
	name := "constant " + strconv.Itoa(len(b.ops))
	b.emit(obj{"op": "object", "to": name})
	return name
}

// opaque gives a value the proof knows nothing about.
func (b *body) opaque(v ssa.Value) {
	t := b.typeName(v.Type())
	if t == "" {
		t = "ref"
	}
	b.emit(obj{"op": "unknown", "type": t, "to": v.Name()})
}

func field(t types.Type, i int) string {
	if p, ok := t.Underlying().(*types.Pointer); ok {
		t = p.Elem()
	}
	return t.Underlying().(*types.Struct).Field(i).Name()
}

// address splits a pointer into an object and a field, so that reads and
// writes name the field.
func (b *body) address(v ssa.Value) (any, string) {
	if x, ok := v.(*ssa.FieldAddr); ok {
		return b.value(x.X), field(x.X.Type(), x.Field)
	}
	return b.value(v), "*"
}

var maths = map[token.Token]string{token.ADD: "add", token.SUB: "sub", token.MUL: "mul"}
var tests = map[token.Token]string{token.EQL: "eq", token.NEQ: "ne", token.LSS: "lt", token.LEQ: "le", token.GTR: "gt", token.GEQ: "ge"}

func (b *body) instr(instr ssa.Instruction) {
	switch x := instr.(type) {
	case *ssa.Alloc:
		b.emit(obj{"op": "new", "to": x.Name()})
	case *ssa.FieldAddr:
		// Reads and writes of plain fields go through address. Everything
		// else needs the address of a struct stored in the object.
		f := field(x.X.Type(), x.Field)
		b.emit(obj{"op": "at", "to": x.Name(), "of": b.value(x.X), "field": f})
	case *ssa.UnOp:
		b.unary(x)
	case *ssa.BinOp:
		b.binary(x)
	case *ssa.Store:
		b.store(x)
	case *ssa.Convert:
		from, to := b.typeName(x.X.Type()), b.typeName(x.Type())
		if number(from) && number(to) {
			b.emit(obj{"op": "cast", "type": to, "to": x.Name(), "value": b.value(x.X)})
		} else {
			b.opaque(x)
		}
	case *ssa.ChangeType:
		b.emit(obj{"op": "let", "to": x.Name(), "value": b.value(x.X)})
	case *ssa.MakeInterface, *ssa.MakeClosure, *ssa.MakeMap, *ssa.MakeSlice, *ssa.MakeChan:
		b.emit(obj{"op": "object", "to": x.(ssa.Value).Name()})
	case *ssa.ChangeInterface:
		b.emit(obj{"op": "let", "to": x.Name(), "value": b.value(x.X)})
	case *ssa.Slice, *ssa.IndexAddr, *ssa.Index, *ssa.Lookup, *ssa.Field:
		// Indexing can panic, but never changes state.
		b.emit(obj{"op": "assume", "why": "indexes stay in range"})
		b.opaque(x.(ssa.Value))
	case *ssa.Call:
		b.call(x)
	case *ssa.Defer:
		name, _ := mutex(&x.Call)
		switch {
		case name == "RUnlock":
		case name == "Unlock" && b.dominatesReturns(x):
			b.defers = append(b.defers, x)
		default:
			b.unsupported("defer other than Unlock")
		}
	case *ssa.RunDefers:
		for i := len(b.defers) - 1; i >= 0; i-- {
			b.emit(obj{"op": "unlock", "of": b.value(b.defers[i].Call.Args[0])})
		}
	case *ssa.Return:
		switch len(x.Results) {
		case 1:
			b.emit(obj{"op": "return", "value": b.value(x.Results[0])})
		default:
			b.emit(obj{"op": "return"})
		}
	case *ssa.Panic:
		b.emit(obj{"op": "fail", "why": "panic"})
	default:
		b.unsupported(describe(instr))
	}
}

func describe(instr ssa.Instruction) string {
	switch instr.(type) {
	case *ssa.Go:
		return "starts a goroutine"
	case *ssa.Select, *ssa.Send:
		return "uses a channel"
	case *ssa.MapUpdate, *ssa.Range, *ssa.Next:
		return "uses a map"
	case *ssa.TypeAssert:
		return "uses a type assertion"
	}
	return fmt.Sprintf("uses %T", instr)
}

func number(t string) bool { return t != "" && t != "ref" && t != "bool" }

func (b *body) dominatesReturns(d *ssa.Defer) bool {
	for _, block := range b.fn.Blocks {
		for _, instr := range block.Instrs {
			if _, ok := instr.(*ssa.RunDefers); ok && !d.Block().Dominates(block) {
				return false
			}
		}
	}
	return true
}

func (b *body) unary(x *ssa.UnOp) {
	switch x.Op {
	case token.MUL:
		t := b.typeName(x.Type())
		if g, ok := x.X.(*ssa.Global); ok {
			if types.Identical(x.Type(), types.Universe.Lookup("error").Type()) {
				b.emit(obj{"op": "assume", "why": "the error variable " + g.Name() + " is not nil"})
				b.emit(obj{"op": "object", "to": x.Name()})
				return
			}
			b.opaque(x)
			return
		}
		if t == "" {
			if isStruct(x.Type()) {
				b.unsupported("copies a whole struct")
				return
			}
			b.opaque(x)
			return
		}
		if _, ok := x.X.(*ssa.IndexAddr); ok {
			b.opaque(x)
			return
		}
		of, f := b.address(x.X)
		b.emit(obj{"op": "get", "to": x.Name(), "of": of, "field": f, "type": t})
	case token.NOT:
		b.emit(obj{"op": "not", "to": x.Name(), "value": b.value(x.X)})
	case token.SUB:
		if t := b.typeName(x.Type()); number(t) {
			b.emit(obj{"op": "sub", "type": t, "to": x.Name(), "args": []any{obj{"int": 0}, b.value(x.X)}})
			return
		}
		b.opaque(x)
	case token.ARROW:
		b.unsupported("uses a channel")
	default:
		b.opaque(x)
	}
}

func (b *body) binary(x *ssa.BinOp) {
	operand := b.typeName(x.X.Type())
	args := func() []any { return []any{b.value(x.X), b.value(x.Y)} }
	if name, ok := maths[x.Op]; ok && number(operand) {
		b.emit(obj{"op": name, "type": operand, "to": x.Name(), "args": args()})
		return
	}
	if name, ok := tests[x.Op]; ok && operand != "" {
		b.emit(obj{"op": name, "to": x.Name(), "args": args()})
		return
	}
	if (x.Op == token.QUO || x.Op == token.REM) && number(operand) {
		if c, ok := x.Y.(*ssa.Const); !ok || c.Int64() == 0 {
			b.emit(obj{"op": "assume", "why": "divisors are not zero"})
		}
	}
	b.opaque(x)
}

func (b *body) store(x *ssa.Store) {
	t := b.typeName(x.Val.Type())
	_, element := x.Addr.(*ssa.IndexAddr)
	_, global := x.Addr.(*ssa.Global)
	if element || global {
		// Neither can be a field of the receiver, unless it is a struct.
		if isStruct(x.Val.Type()) {
			b.unsupported("copies a whole struct")
			return
		}
		// A new object could become reachable through it.
		if t == "ref" {
			b.emit(obj{"op": "object", "to": "element"})
			b.emit(obj{"op": "put", "of": "element", "field": "[]", "type": "ref", "value": b.value(x.Val)})
		}
		return
	}
	if isStruct(x.Val.Type()) {
		b.unsupported("copies a whole struct")
		return
	}
	value := b.value(x.Val)
	if t == "" {
		t = "ref"
	}
	of, f := b.address(x.Addr)
	b.emit(obj{"op": "put", "of": of, "field": f, "type": t, "value": value})
}

// mutex is the method of a sync mutex that a call invokes, if it is one.
func mutex(c *ssa.CallCommon) (string, bool) {
	callee := c.StaticCallee()
	if callee == nil || callee.Pkg == nil || callee.Pkg.Pkg.Path() != "sync" || callee.Signature.Recv() == nil {
		return "", false
	}
	recv := callee.Signature.Recv().Type().String()
	return callee.Name(), recv == "*sync.Mutex" || recv == "*sync.RWMutex"
}

func (b *body) call(x *ssa.Call) {
	if name, ok := mutex(&x.Call); ok {
		of := b.value(x.Call.Args[0])
		switch name {
		case "Lock":
			b.emit(obj{"op": "lock", "of": of})
		case "Unlock":
			b.emit(obj{"op": "unlock", "of": of})
		case "RLock", "RUnlock":
			// A read lock does not exclude other readers.
		default:
			b.unsupported("calls " + name)
		}
		return
	}
	if builtin, ok := x.Call.Value.(*ssa.Builtin); ok {
		switch builtin.Name() {
		case "len", "cap", "print", "println", "min", "max":
			b.opaque(x)
		case "ssa:wrapnilchk":
			b.emit(obj{"op": "let", "to": x.Name(), "value": b.value(x.Call.Args[0])})
		default:
			b.unsupported("calls " + builtin.Name())
		}
		return
	}
	callee := x.Call.StaticCallee()
	if callee == nil {
		b.unsupported("calls a function chosen at run time")
		return
	}
	if len(callee.FreeVars) > 0 {
		b.unsupported("calls a closure")
		return
	}
	if quiet(callee) {
		b.emit(obj{"op": "assume", "why": callee.String() + " does not change the state"})
		if t := x.Type(); t.String() == "error" {
			b.emit(obj{"op": "object", "to": x.Name()})
		} else {
			b.opaque(x)
		}
		return
	}
	args := []any{}
	for _, a := range x.Call.Args {
		args = append(args, b.value(a))
	}
	b.todo = append(b.todo, callee)
	b.emit(obj{"op": "call", "to": x.Name(), "function": callee.String(), "args": args})
}

// quiet functions only print or build an error.
func quiet(f *ssa.Function) bool {
	if f.Pkg == nil {
		return false
	}
	switch f.Pkg.Pkg.Path() {
	case "log", "log/slog":
		return !strings.HasPrefix(f.Name(), "Fatal") && !strings.HasPrefix(f.Name(), "Panic")
	case "errors":
		return f.Name() != "As"
	case "fmt":
		return !strings.Contains(strings.ToLower(f.Name()), "scan")
	}
	return false
}
