import com.sun.source.tree.*;
import com.sun.source.util.*;
import java.nio.file.Path;
import java.util.*;
import javax.lang.model.element.*;
import javax.lang.model.type.TypeKind;
import javax.tools.*;

class Symbols {
    public static void main(String[] args) throws Exception {
        var compiler = ToolProvider.getSystemJavaCompiler();
        var errors = new DiagnosticCollector<JavaFileObject>();
        try (var files = compiler.getStandardFileManager(errors, null, java.nio.charset.StandardCharsets.UTF_8)) {
            var inputs = files.getJavaFileObjectsFromStrings(Arrays.asList(args).subList(3, args.length));
            var task = (JavacTask) compiler.getTask(null, files, errors,
                List.of("-proc:none", "-classpath", args[0]), null, inputs);
            var units = task.parse();
            task.analyze();
            for (var d : errors.getDiagnostics()) {
                if (d.getKind() == Diagnostic.Kind.ERROR) throw new IllegalArgumentException(d.toString());
            }
            var types = task.getTypes();
            var elements = task.getElements();
            var contract = Objects.requireNonNull(elements.getTypeElement(args[1]), "unknown interface");
            var trees = Trees.instance(task);
            for (var unit : units) {
                new TreePathScanner<Void, Void>() {
                    @Override public Void visitMethodInvocation(MethodInvocationTree node, Void unused) {
                        var caller = getCurrentPath().getParentPath();
                        while (caller != null && !(caller.getLeaf() instanceof MethodTree))
                            caller = caller.getParentPath();
                        var target = trees.getElement(getCurrentPath());
                        var dest = target == null ? null : trees.getPath(target);
                        if (caller != null && dest != null && dest.getLeaf() instanceof MethodTree fn
                                && target.getKind() == ElementKind.METHOD) {
                            var file = Objects.requireNonNull(dest.getCompilationUnit(), "missing method source");
                            var positions = trees.getSourcePositions();
                            System.out.printf("edge\t%s\t%d\t%s\t%s\t%d%n",
                                Path.of(unit.getSourceFile().toUri()),
                                unit.getLineMap().getLineNumber(positions.getStartPosition(unit, caller.getLeaf())),
                                fn.getName(), Path.of(file.getSourceFile().toUri()),
                                file.getLineMap().getLineNumber(positions.getStartPosition(file, fn)));
                        }
                        return super.visitMethodInvocation(node, unused);
                    }

                    @Override public Void visitMethod(MethodTree node, Void unused) {
                        if (node.getBody() != null && trees.getElement(getCurrentPath()) instanceof ExecutableElement impl
                                && impl.getEnclosingElement() instanceof TypeElement cls) {
                            for (var iface : cls.getInterfaces()) {
                                for (var member : types.asElement(iface).getEnclosedElements()) {
                                    if (!(member instanceof ExecutableElement base) || !elements.overrides(impl, base, cls)) continue;
                                    var declaration = trees.getPath(base);
                                    if (declaration == null) continue;
                                    var src = Objects.requireNonNull(declaration.getCompilationUnit(), "missing interface source");
                                    var pos = trees.getSourcePositions();
                                    System.out.printf("edge\t%s\t%d\tdispatch\t%s\t%d%n",
                                        Path.of(src.getSourceFile().toUri()),
                                        src.getLineMap().getLineNumber(pos.getStartPosition(src, declaration.getLeaf())),
                                        Path.of(unit.getSourceFile().toUri()),
                                        unit.getLineMap().getLineNumber(pos.getStartPosition(unit, node)));
                                }
                            }
                        }
                        if (node.getBody() != null && node.getName().contentEquals(args[2])) {
                            var fn = (ExecutableElement) trees.getElement(getCurrentPath());
                            var owner = (TypeElement) fn.getEnclosingElement();
                            if (!owner.getSimpleName().isEmpty() && types.isSubtype(owner.asType(), contract.asType())
                                && fn.getReturnType().getKind() == TypeKind.BOOLEAN
                                && fn.getParameters().size() == 1
                                && fn.getParameters().get(0).asType().getKind() == TypeKind.INT
                                && elements.getAllMembers(contract).stream().anyMatch(m ->
                                    m instanceof ExecutableElement base && elements.overrides(fn, base, owner))) {
                                long pos = trees.getSourcePositions().getStartPosition(unit, node);
                                System.out.printf("%s\t%s\t%d%n", owner.getSimpleName(),
                                    Path.of(unit.getSourceFile().toUri()), unit.getLineMap().getLineNumber(pos));
                            }
                        }
                        return super.visitMethod(node, unused);
                    }
                }.scan(unit, null);
            }
        }
    }
}
