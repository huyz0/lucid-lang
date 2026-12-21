const ts = require("typescript");
const path = require("node:path");
const [entry, host, method] = process.argv.slice(2);
const config = ts.findConfigFile(path.dirname(entry), ts.sys.fileExists);
if (!config) throw Error("Missing tsconfig.json");
process.chdir(path.dirname(config));
const raw = ts.readConfigFile(config, ts.sys.readFile);
const options = ts.parseJsonConfigFileContent(raw.config, ts.sys, path.dirname(config));
const program = ts.createProgram(options.fileNames, options.options);
const errors = [raw.error, ...options.errors, ...ts.getPreEmitDiagnostics(program)].filter(Boolean);
if (errors.length) throw Error(ts.formatDiagnostics(errors, {
  getCanonicalFileName: n => n, getCurrentDirectory: ts.sys.getCurrentDirectory, getNewLine: () => "\n"
}));
const checker = program.getTypeChecker();
const source = program.getSourceFile(entry);
const contract = source.statements.find(n => ts.isInterfaceDeclaration(n) && n.name.text === host);
if (!contract) throw Error("Expected contract interface in " + entry);
const type = checker.getTypeAtLocation(contract);
if (!type.getProperty(method)) throw Error("Unknown contract method");
for (const file of program.getSourceFiles()) {
  if (file.isDeclarationFile) continue;
  function visit(node, caller) {
    if (ts.isFunctionLike(node)) {
      caller = (ts.isMethodDeclaration(node) || ts.isFunctionDeclaration(node)) && node.name;
    }
    if (caller && ts.isCallExpression(node)) {
      const target = checker.getResolvedSignature(node)?.declaration;
      if (target?.name &&
          (ts.isMethodSignature(target) || ts.isMethodDeclaration(target) || ts.isFunctionDeclaration(target))) {
        const dest = target.getSourceFile();
        console.log(["edge", file.fileName,
          file.getLineAndCharacterOfPosition(caller.getStart(file)).line + 1,
          target.name.getText(dest), dest.fileName,
          dest.getLineAndCharacterOfPosition(target.name.getStart(dest)).line + 1,
        ].join("\t"));
      }
    }
    ts.forEachChild(node, child => visit(child, caller));
  }
  visit(file);
  for (const cls of file.statements) {
    if (!ts.isClassDeclaration(cls) || !cls.name) continue;
    const owner = checker.getTypeAtLocation(cls);
    for (const clause of cls.heritageClauses ?? []) {
      if (clause.token !== ts.SyntaxKind.ImplementsKeyword) continue;
      for (const ref of clause.types) {
        const iface = checker.getTypeAtLocation(ref);
        if (!checker.isTypeAssignableTo(owner, iface)) continue;
        for (const member of iface.getProperties()) {
          const base = member.valueDeclaration;
          const impl = owner.getProperty(member.name)?.valueDeclaration;
          if (!base || !ts.isMethodSignature(base) || !impl || impl.parent !== cls ||
              !ts.isMethodDeclaration(impl) || !impl.body) continue;
          const src = base.getSourceFile();
          console.log(["edge", src.fileName,
            src.getLineAndCharacterOfPosition(base.name.getStart(src)).line + 1,
            "dispatch", file.fileName,
            file.getLineAndCharacterOfPosition(impl.name.getStart(file)).line + 1,
          ].join("\t"));
        }
      }
    }
    if (!checker.isTypeAssignableTo(owner, type)) continue;
    const decl = owner.getProperty(method)?.valueDeclaration;
    if (!decl || !ts.isMethodDeclaration(decl) || decl.parent !== cls || !decl.body) continue;
    const sig = checker.getSignatureFromDeclaration(decl);
    if (sig.parameters.length !== 1 || checker.getTypeAtLocation(decl.parameters[0]).flags !== ts.TypeFlags.Number) continue;
    const result = checker.getAwaitedType(sig.getReturnType());
    if (!result || !(result.flags & ts.TypeFlags.Boolean)) continue;
    const line = file.getLineAndCharacterOfPosition(decl.name.getStart(file)).line + 1;
    console.log([cls.name.text, file.fileName, line].join("\t"));
  }
}
