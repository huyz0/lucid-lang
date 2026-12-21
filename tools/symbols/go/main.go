// Print compiler-resolved implementations in the selected package.
package main

import (
	"fmt"
	"go/ast"
	"go/types"
	"os"

	"golang.org/x/tools/go/packages"
	"golang.org/x/tools/go/types/typeutil"
)

func main() {
	cfg := &packages.Config{Mode: packages.LoadAllSyntax, Dir: os.Args[1]}
	pkgs, err := packages.Load(cfg, ".")
	if err != nil || len(pkgs) != 1 || packages.PrintErrors(pkgs) > 0 {
		fmt.Fprintln(os.Stderr, "cannot type check package", err)
		os.Exit(1)
	}
	pkg := pkgs[0]
	for _, file := range pkg.Syntax {
		for _, decl := range file.Decls {
			fn, ok := decl.(*ast.FuncDecl)
			if !ok || fn.Body == nil {
				continue
			}
			from := pkg.Fset.PositionFor(fn.Name.Pos(), false)
			ast.Inspect(fn.Body, func(n ast.Node) bool {
				if _, closure := n.(*ast.FuncLit); closure {
					return false
				}
				if call, ok := n.(*ast.CallExpr); ok {
					target := typeutil.StaticCallee(pkg.TypesInfo, call)
					if target == nil {
						// An interface invocation has no single static callee.
						if sel, ok := call.Fun.(*ast.SelectorExpr); ok {
							if selection := pkg.TypesInfo.Selections[sel]; selection != nil {
								if iface, ok := selection.Recv().Underlying().(*types.Interface); ok {
									target, _ = selection.Obj().(*types.Func)
									for _, name := range pkg.Types.Scope().Names() {
										obj, ok := pkg.Types.Scope().Lookup(name).(*types.TypeName)
										if !ok || obj.IsAlias() {
											continue
										}
										t, ok := obj.Type().(*types.Named)
										if !ok || types.IsInterface(t) || !types.Implements(t, iface) {
											continue
										}
										impl, _, _ := types.LookupFieldOrMethod(t, false, pkg.Types, target.Name())
										if impl == nil || impl.Pkg() != pkg.Types {
											continue
										}
										base := pkg.Fset.PositionFor(target.Pos(), false)
										to := pkg.Fset.PositionFor(impl.Pos(), false)
										fmt.Printf("edge\t%s\t%d\tdispatch\t%s\t%d\n", base.Filename, base.Line, to.Filename, to.Line)
									}
								}
							}
						}
					}
					if target != nil && target.Pkg() == pkg.Types {
						to := pkg.Fset.PositionFor(target.Pos(), false)
						fmt.Printf("edge\t%s\t%d\t%s\t%s\t%d\n", from.Filename, from.Line, target.Name(), to.Filename, to.Line)
					}
				}
				return true
			})
		}
	}
	scope := pkg.Types.Scope()
	obj := scope.Lookup(os.Args[2])
	if obj == nil {
		fmt.Fprintln(os.Stderr, "unknown contract type", os.Args[2])
		os.Exit(1)
	}
	iface, ok := obj.Type().Underlying().(*types.Interface)
	if !ok {
		fmt.Fprintln(os.Stderr, "expected interface", os.Args[2])
		os.Exit(1)
	}
	if method, _, _ := types.LookupFieldOrMethod(iface, false, pkg.Types, os.Args[3]); method == nil {
		fmt.Fprintln(os.Stderr, "unknown contract method", os.Args[3])
		os.Exit(1)
	}
	for _, name := range scope.Names() {
		decl, ok := scope.Lookup(name).(*types.TypeName)
		if !ok || decl.IsAlias() {
			continue
		}
		typ, ok := decl.Type().(*types.Named)
		if !ok || !types.Implements(types.NewPointer(typ), iface) {
			continue
		}
		for i := 0; i < typ.NumMethods(); i++ {
			f := typ.Method(i)
			if f.Name() != os.Args[3] {
				continue
			}
			sig := f.Type().(*types.Signature)
			if sig.Params().Len() != 1 || !types.Identical(sig.Params().At(0).Type(), types.Typ[types.Int]) || sig.Results().Len() != 1 || !types.Identical(sig.Results().At(0).Type(), types.Typ[types.Bool]) {
				continue
			}
			pos := pkg.Fset.PositionFor(f.Pos(), false)
			fmt.Printf("%s\t%s\t%d\n", name, pos.Filename, pos.Line)
		}
	}
}
