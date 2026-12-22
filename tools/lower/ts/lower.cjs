// Prints one TypeScript method, and the functions it calls, in the format
// described in design/flow-format.md.
//
//     node lower.cjs bank.ts Bank transfer
//
// It uses the TypeScript compiler of the project that contains the file.
"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { createRequire } = require("node:module");

/** Something the translation cannot express. */
class Unsupported extends Error {}

/** @type {import("typescript")} */
let ts;

function compiler(file) {
  for (const from of [file, path.join(process.cwd(), "index.js"), process.env.LUCID_TYPESCRIPT]) {
    if (!from) continue;
    try {
      return createRequire(from)("typescript");
    } catch {
      // Try the next place.
    }
  }
  throw new Error(
    "cannot find the package typescript. Install it in the project, " +
      "or set LUCID_TYPESCRIPT to a file next to a node_modules directory that has it",
  );
}

function load(file) {
  const config = ts.findConfigFile(path.dirname(file), ts.sys.fileExists);
  let options = { strict: true, target: ts.ScriptTarget.ES2022 };
  let names = [];
  if (config) {
    const read = ts.readConfigFile(config, ts.sys.readFile);
    const parsed = ts.parseJsonConfigFileContent(read.config ?? {}, ts.sys, path.dirname(config));
    const error = read.error ?? parsed.errors.find((e) => e.code !== 18003);
    if (error) throw new Error(text(error));
    ({ options, fileNames: names } = parsed);
  }
  if (!(options.strictNullChecks ?? options.strict)) {
    throw new Error("the proof needs the compiler option strictNullChecks");
  }
  const program = ts.createProgram([...new Set([...names, file])], { ...options, noEmit: true });
  return { program, root: config ? path.dirname(config) : path.dirname(file) };
}

function text(diagnostic) {
  const message = ts.flattenDiagnosticMessageText(diagnostic.messageText, "\n");
  if (!diagnostic.file) return message;
  const { line } = diagnostic.file.getLineAndCharacterOfPosition(diagnostic.start);
  return `${path.basename(diagnostic.file.fileName)}:${line + 1}: ${message}`;
}

const NULL = { null: true };

/**
 * A value is an operand and its kind: "num", "bool", "ref", or "any" for a
 * value of which nothing is known.
 */
const ANY = { kind: "any" };

class Lowering {
  constructor(program, root) {
    this.program = program;
    this.checker = program.getTypeChecker();
    this.root = root;
    this.functions = {};
    this.queue = [];
    this.checked = new Set();
    /** Classes that extend each class of the project. */
    this.children = new Map();
    for (const file of program.getSourceFiles()) {
      if (!this.outside(file)) this.inherit(file);
    }
  }

  inherit(node) {
    if (ts.isClassLike(node)) {
      const parent = node.heritageClauses?.find((c) => c.token === ts.SyntaxKind.ExtendsKeyword);
      const type = parent && this.checker.getTypeAtLocation(parent.types[0]);
      const symbol = type?.getSymbol();
      if (symbol) this.children.set(symbol, [...(this.children.get(symbol) ?? []), node]);
    }
    ts.forEachChild(node, (child) => this.inherit(child));
  }

  /** Whether a file belongs to a library. */
  outside(file) {
    return file.isDeclarationFile || file.fileName.includes("/node_modules/");
  }

  lower(file, name, method) {
    const source = this.program.getSourceFile(file);
    const host = source.statements.find((s) => ts.isClassDeclaration(s) && s.name?.text === name);
    if (!host) throw new Error(`${path.basename(file)} has no class ${name}`);
    const type = this.checker.getTypeAtLocation(host);
    const member = this.member(type, method);
    const body = member && callable(member);
    if (!body?.body) throw new Error(`${name} has no method ${method}`);
    if (body.asteriskToken) throw new Error(`${method} is a generator`);
    const fields = this.checker
      .getPropertiesOfType(type)
      .filter((p) => p.flags & ts.SymbolFlags.Property && p.valueDeclaration)
      .filter((p) => this.kind(this.checker.getTypeOfSymbolAtLocation(p, host)) !== "ref")
      .map((p) => fieldName(p));
    if (new Set(fields).size < fields.length) {
      throw new Error(`${name} has a field and a private field with one name`);
    }
    const entry = this.request(body, type, body.parameters.length, true);
    while (this.queue.length) {
      const [id, ...rest] = this.queue.pop();
      this.functions[id] = new Body(this, ...rest).translate();
    }
    return { lucid_flow: 1, entry, fields, functions: this.functions };
  }

  /** The declaration of a member, which can come from a class it extends. */
  member(type, name) {
    const symbol =
      type.getProperty(name) ??
      this.checker.getPropertiesOfType(type).find((p) => p.name.startsWith("__#") && fieldName(p) === name);
    return symbol?.valueDeclaration;
  }

  /** The id of a function, called on an object of a type. */
  request(decl, host, count, entry = false) {
    const file = decl.getSourceFile();
    if (!this.checked.has(file)) {
      this.checked.add(file);
      const [error] = [
        ...this.program.getSyntacticDiagnostics(file),
        ...this.program.getSemanticDiagnostics(file),
      ];
      if (error) throw new Error(text(error));
    }
    const decorated = [decl, host?.getSymbol()?.valueDeclaration].some(
      (d) => d && ts.canHaveDecorators(d) && ts.getDecorators(d)?.length,
    );
    if (decorated) throw new Unsupported(`a decorator can replace ${decl.name?.getText()}`);
    const place = `${path.relative(this.root, file.fileName)}:${decl.pos}`;
    const id = `${entry ? "entry " : ""}${place} ${host ? this.checker.typeToString(host) : ""} ${count}`;
    if (!(id in this.functions)) {
      this.functions[id] = null;
      this.queue.push([id, decl, host, count, entry]);
    }
    return id;
  }

  /** How values of a type are stored. */
  kind(type) {
    const parts = type.isUnion() ? type.types : [type];
    const all = (flags) => parts.length > 0 && parts.every((p) => p.flags & flags);
    if (all(ts.TypeFlags.NumberLike)) return "num";
    if (all(ts.TypeFlags.BooleanLike)) return "bool";
    return "ref";
  }

  /** Whether every value of a type is an object, null or undefined. */
  objects(type) {
    const parts = type.isUnion() ? type.types : [type];
    const flags =
      ts.TypeFlags.Object | ts.TypeFlags.NonPrimitive | ts.TypeFlags.Null | ts.TypeFlags.Undefined;
    return parts.every((p) => p.flags & flags);
  }
}

/** The name of a property. A private `#n` is `n` in a model. */
function fieldName(symbol) {
  const name = symbol.valueDeclaration?.name;
  return name && ts.isPrivateIdentifier(name) ? name.text.slice(1) : symbol.name;
}

/** The function that a declaration holds. */
function callable(decl) {
  if (ts.isMethodDeclaration(decl) || ts.isFunctionDeclaration(decl) || ts.isAccessor(decl)) {
    return decl;
  }
  let value = ts.isPropertyDeclaration(decl) || ts.isVariableDeclaration(decl) ? decl.initializer : undefined;
  while (value && ts.isParenthesizedExpression(value)) value = value.expression;
  return value && (ts.isArrowFunction(value) || ts.isFunctionExpression(value)) ? value : undefined;
}

const MATH = { Plus: "add", Minus: "sub", Asterisk: "mul" };

class Body {
  constructor(low, decl, host, count, entry) {
    Object.assign(this, { low, checker: low.checker, decl, host, count, entry });
    this.blocks = [[]];
    this.at = 0;
    this.registers = 0;
    this.locals = new Map();
    /** Blocks for `break` and `continue`. */
    this.targets = [];
    /** `finally` blocks around the current statement. */
    this.finals = [];
    this.catch = undefined;
    this.node = decl;
  }

  translate() {
    const { decl } = this;
    const file = decl.getSourceFile();
    const params = [];
    if (this.host) params.push({ name: "this", type: "ref" });
    const starts = [];
    for (const [i, param] of decl.parameters.entries()) {
      if (ts.isIdentifier(param.name) && param.name.text === "this") {
        throw new Error(`${this.name()} declares the type of this`);
      }
      if (param.dotDotDotToken) {
        starts.push(() => this.bind(param.name, ANY));
        continue;
      }
      if (i >= this.count) {
        starts.push(() =>
          this.bind(param.name, param.initializer ? this.expression(param.initializer) : this.nothing()),
        );
        continue;
      }
      const kind = this.paramKind(param);
      const name = this.entry && ts.isIdentifier(param.name) ? param.name.text : `p${i}`;
      params.push({ name, type: kind });
      starts.push(() => this.bind(param.name, { v: name, kind }));
    }
    const { line } = file.getLineAndCharacterOfPosition(decl.getStart());
    this.guard(() => {
      if (decl.asteriskToken) throw new Unsupported(`${this.name()} is a generator`);
      for (const start of starts) start();
      if (ts.isBlock(decl.body)) {
        this.block(decl.body);
        this.finish(this.nothing());
      } else {
        this.finish(this.expression(decl.body));
      }
    });
    for (const block of this.blocks) {
      const end = block.findIndex((op) =>
        ["jump", "branch", "return", "fail", "unsupported", "unreachable"].includes(op.op),
      );
      if (end < 0) block.push({ op: "unreachable" });
      else block.length = end + 1;
    }
    return {
      name: this.name(),
      file: path.relative(this.low.root, file.fileName),
      line: line + 1,
      params,
      result: this.entry && this.outcome() ? "bool" : "other",
      ...(this.entry ? { atomic: "JavaScript runs it to the end, since it never waits" } : {}),
      blocks: this.blocks,
    };
  }

  name() {
    const { decl } = this;
    const named = decl.name ?? decl.parent?.name;
    return named?.getText() ?? "a function";
  }

  /** The model gives a value for a parameter that can be left out. */
  paramKind(param) {
    const type = this.checker.getTypeAtLocation(param);
    return this.low.kind(this.entry ? this.checker.getNonNullableType(type) : type);
  }

  /** The type of the result, also of an async method. */
  resultType() {
    const signature = this.checker.getSignatureFromDeclaration(this.decl);
    const type = this.checker.getReturnTypeOfSignature(signature);
    return this.checker.getAwaitedType(type) ?? type;
  }

  /** How the entry method reports that it refused a call. */
  outcome() {
    const type = this.resultType();
    if (this.low.kind(type) === "bool") return "itself";
    for (const name of ["ok", "success"]) {
      const property = type.getProperty(name);
      const at = property && this.checker.getTypeOfSymbolAtLocation(property, this.decl);
      if (at && this.low.kind(at) === "bool") return name;
    }
    return undefined;
  }

  // Blocks and operations

  op(op, fields = {}) {
    const file = this.node.getSourceFile();
    const { line } = file.getLineAndCharacterOfPosition(this.node.getStart());
    const own = file === this.decl.getSourceFile() ? { line: line + 1 } : {};
    const handler = this.catch === undefined ? {} : { catch: this.catch };
    this.blocks[this.at].push({ op, ...fields, ...own, ...handler });
  }

  value(op, fields = {}) {
    const to = `$${this.registers++}`;
    this.op(op, { to, ...fields });
    return to;
  }

  newBlock() {
    return this.blocks.push([]) - 1;
  }

  /** End the block. What follows, if anything, cannot run. */
  end(op, fields) {
    this.op(op, fields);
    this.at = this.newBlock();
  }

  jump(to) {
    this.end("jump", { "to-block": to });
  }

  branch(test, then, other) {
    this.end("branch", { if: test, then, else: other });
  }

  start(block) {
    this.jump(block);
    this.at = block;
  }

  /** Run one of two alternatives, and continue after both. */
  choose(test, then, other = () => {}) {
    const [a, b, end] = [this.newBlock(), this.newBlock(), this.newBlock()];
    this.branch(test, a, b);
    this.at = a;
    then();
    this.jump(end);
    this.at = b;
    other();
    this.start(end);
  }

  /** One of two values that are computed in branches of their own. */
  pick(test, kind, then, other) {
    const to = `$${this.registers++}`;
    const set = (value) => () => this.op("let", { to, value: this.as(value(), kind).v });
    this.choose(test, set(then), set(other));
    return { v: to, kind };
  }

  /** Translate a part, and stop the proof where it cannot be expressed. */
  guard(part) {
    try {
      part();
    } catch (error) {
      if (!(error instanceof Unsupported)) throw error;
      this.end("unsupported", { why: error.message });
    }
  }

  assume(why) {
    this.op("assume", { why });
  }

  // Values

  nothing() {
    return { v: NULL, kind: "ref" };
  }

  /** Any value of a kind. */
  unknown(kind) {
    if (kind === "num") this.assume("numbers of unknown origin are whole and not NaN");
    return { v: this.value("unknown", { type: kind }), kind };
  }

  /** Something that is not null. */
  object() {
    return { v: this.value("object"), kind: "ref" };
  }

  as(value, kind) {
    if (value.kind === kind) return value;
    if (kind === "any") return ANY;
    if (kind === "ref" && value.kind !== "any") return this.object();
    return this.unknown(kind);
  }

  test(op, a, b) {
    return { v: this.value(op, { args: [a, b] }), kind: "bool" };
  }

  not(value) {
    return { v: this.value("not", { value: value.v }), kind: "bool" };
  }

  /** Whether a condition counts as true. */
  truth(node) {
    const value = this.expression(node);
    return this.truthy(value, this.checker.getTypeAtLocation(node)).v;
  }

  truthy(value, type) {
    if (value.kind === "bool") return value;
    if (value.kind === "num") return this.test("ne", value.v, { int: 0 });
    if (value.kind === "ref" && this.low.objects(type)) return this.test("ne", value.v, NULL);
    return this.unknown("bool");
  }

  /** Give a value to code that the proof does not follow. */
  escape(value) {
    if (value.kind !== "ref") return value;
    return { v: this.value("escape", { value: value.v }), kind: "ref" };
  }

  // Statements

  block(node) {
    for (const statement of node.statements) this.statement(statement);
  }

  statement(node) {
    this.node = node;
    if (ts.isBlock(node)) this.block(node);
    else if (ts.isExpressionStatement(node)) this.expression(node.expression);
    else if (ts.isVariableStatement(node)) this.variables(node.declarationList);
    else if (ts.isIfStatement(node)) {
      this.choose(
        this.truth(node.expression),
        () => this.statement(node.thenStatement),
        () => node.elseStatement && this.statement(node.elseStatement),
      );
    } else if (ts.isReturnStatement(node)) {
      const value = node.expression ? this.expression(node.expression) : this.nothing();
      this.node = node;
      this.finish(value);
    } else if (ts.isThrowStatement(node)) {
      this.expression(node.expression);
      this.node = node;
      this.end("fail", { why: "throw" });
    } else if (ts.isTryStatement(node)) this.attempt(node);
    else if (ts.isIterationStatement(node, false)) this.loop(node, undefined);
    else if (ts.isSwitchStatement(node)) this.switch(node);
    else if (ts.isLabeledStatement(node)) {
      const label = node.label.text;
      if (ts.isIterationStatement(node.statement, false)) return this.loop(node.statement, label);
      const end = this.newBlock();
      this.inside({ label, break: end, labeled: true }, () => this.statement(node.statement));
      this.start(end);
    } else if (ts.isBreakOrContinueStatement(node)) this.leave(node);
    else if (
      !ts.isEmptyStatement(node) &&
      !ts.isFunctionDeclaration(node) &&
      !ts.isTypeAliasDeclaration(node) &&
      !ts.isInterfaceDeclaration(node)
    ) {
      throw new Unsupported(`cannot translate ${ts.SyntaxKind[node.kind]}`);
    }
  }

  variables(list) {
    if (list.flags & ts.NodeFlags.Using) {
      throw new Unsupported("disposes a variable");
    }
    for (const decl of list.declarations) {
      this.node = decl;
      this.bind(decl.name, decl.initializer ? this.expression(decl.initializer) : ANY);
    }
  }

  /** Give a value to a new variable, or to the variables of a pattern. */
  bind(name, value) {
    if (ts.isIdentifier(name)) {
      const symbol = this.checker.getSymbolAtLocation(name);
      const at = this.locals.get(symbol) ?? {
        reg: `${name.text}:${this.locals.size}`,
        kind: this.localKind(name, value),
      };
      this.locals.set(symbol, at);
      this.op("let", { to: at.reg, value: this.as(value, at.kind).v });
      return;
    }
    for (const part of name.elements) {
      if (ts.isOmittedExpression(part)) continue;
      let from = ANY;
      const key = part.propertyName ?? part.name;
      const plain = ts.isObjectBindingPattern(name) && !part.dotDotDotToken && ts.isIdentifier(key);
      if (ts.isComputedPropertyName(key)) throw new Unsupported("a pattern computes a name");
      if (plain && value.kind === "ref") {
        const type = this.checker.getTypeAtLocation(name);
        const symbol = type.getProperty(key.text);
        this.data(symbol, part.name);
        from = this.read(value, symbol, this.symbolType(symbol, name));
        from = this.constant(symbol.valueDeclaration) ?? from;
      }
      if (part.initializer && from.kind !== "num" && from.kind !== "bool") {
        const kind = this.low.kind(this.checker.getTypeAtLocation(part.name));
        const absent =
          from.kind === "ref" ? this.test("eq", from.v, NULL) : this.unknown("bool");
        const given = from;
        from = this.pick(absent.v, kind, () => this.expression(part.initializer), () => given);
      }
      this.bind(part.name, from);
    }
  }

  localKind(name, value) {
    const kind = this.low.kind(this.checker.getTypeAtLocation(name));
    // The entry method gets a number for `n?: number`.
    const given = this.entry && ts.isParameter(name.parent) ? value.kind : kind;
    return given === "any" ? kind : given;
  }

  inside(target, part) {
    this.targets.push({ ...target, finals: this.finals.length });
    part();
    this.targets.pop();
  }

  leave(node) {
    const kind = ts.isBreakStatement(node) ? "break" : "continue";
    const target = this.targets.findLast(
      (t) => t[kind] !== undefined && (node.label ? t.label === node.label.text : !t.labeled),
    );
    this.unwind(target.finals, () => this.jump(target[kind]));
  }

  /** Run the `finally` blocks up to a depth, and then leave. */
  unwind(depth, leave) {
    const saved = [this.finals, this.catch, this.targets];
    while (this.finals.length > depth) {
      const last = this.finals.at(-1);
      this.finals = this.finals.slice(0, -1);
      this.catch = last.catch;
      this.targets = last.targets;
      this.block(last.block);
    }
    leave();
    [this.finals, this.catch, this.targets] = saved;
  }

  finish(value) {
    const { node } = this;
    let result = value;
    const outcome = this.entry && this.outcome();
    if (outcome === "itself") result = this.as(value, "bool");
    else if (outcome) {
      const symbol = this.resultType().getProperty(outcome);
      const known = value.kind === "ref" ? value : this.object();
      result = this.read(known, symbol, this.symbolType(symbol, this.decl));
    } else if (!this.entry) result = this.as(value, this.low.kind(this.resultType()));
    else result = this.nothing();
    // A `finally` block can change the variable that was returned.
    const reg = this.value("let", { value: result.v });
    this.unwind(0, () => {
      this.node = node;
      this.end("return", { value: reg });
    });
  }

  attempt(node) {
    const { catchClause, finallyBlock } = node;
    const outer = this.catch;
    const [handler, after] = [this.newBlock(), this.newBlock()];
    const around = (part) => {
      if (finallyBlock) {
        this.finals = [...this.finals, { block: finallyBlock, catch: outer, targets: this.targets }];
      }
      part();
      if (finallyBlock) this.finals = this.finals.slice(0, -1);
    };
    const last = () => {
      this.catch = outer;
      if (finallyBlock) this.block(finallyBlock);
      this.jump(after);
    };
    this.catch = handler;
    around(() => this.guard(() => this.block(node.tryBlock)));
    last();
    this.at = handler;
    if (catchClause) {
      const failed = finallyBlock ? this.newBlock() : undefined;
      this.catch = failed ?? outer;
      around(() =>
        this.guard(() => {
          if (catchClause.variableDeclaration) this.bind(catchClause.variableDeclaration.name, ANY);
          this.block(catchClause.block);
        }),
      );
      last();
      if (failed === undefined) {
        this.at = after;
        return;
      }
      this.at = failed;
    }
    this.catch = outer;
    this.block(finallyBlock);
    this.end("fail", {});
    this.at = after;
  }

  loop(node, label) {
    const [test, step, end] = [this.newBlock(), this.newBlock(), this.newBlock()];
    const first = this.newBlock();
    if (ts.isForStatement(node) && node.initializer) {
      if (ts.isVariableDeclarationList(node.initializer)) this.variables(node.initializer);
      else this.expression(node.initializer);
    }
    if (ts.isForOfStatement(node) || ts.isForInStatement(node)) {
      if (node.awaitModifier) throw new Unsupported("await lets other calls run");
      this.escape(this.expression(node.expression));
    }
    this.jump(ts.isDoStatement(node) ? first : test);
    this.at = test;
    this.node = node;
    let more;
    if (ts.isForStatement(node)) more = node.condition ? this.truth(node.condition) : true;
    else if (ts.isWhileStatement(node) || ts.isDoStatement(node)) more = this.truth(node.expression);
    else more = this.unknown("bool").v;
    this.branch(more, first, end);
    this.at = first;
    if (ts.isForOfStatement(node) || ts.isForInStatement(node)) {
      if (!ts.isVariableDeclarationList(node.initializer)) {
        throw new Unsupported("a loop assigns to a variable from outside");
      }
      this.bind(node.initializer.declarations[0].name, ANY);
    }
    this.inside({ label, break: end, continue: step }, () => this.statement(node.statement));
    this.start(step);
    this.node = node;
    if (ts.isForStatement(node) && node.incrementor) this.expression(node.incrementor);
    this.jump(test);
    this.at = end;
  }

  switch(node) {
    const value = this.expression(node.expression);
    const type = this.checker.getTypeAtLocation(node.expression);
    const end = this.newBlock();
    const { clauses } = node.caseBlock;
    const blocks = clauses.map(() => this.newBlock());
    for (const [i, clause] of clauses.entries()) {
      if (ts.isDefaultClause(clause)) continue;
      this.node = clause;
      const other = this.expression(clause.expression);
      const at = this.checker.getTypeAtLocation(clause.expression);
      const next = this.newBlock();
      this.branch(this.equal(value, type, other, at, true).v, blocks[i], next);
      this.at = next;
    }
    const other = clauses.findIndex((c) => ts.isDefaultClause(c));
    this.jump(other < 0 ? end : blocks[other]);
    this.inside({ break: end }, () => {
      for (const [i, clause] of clauses.entries()) {
        this.at = blocks[i];
        this.block(clause);
        this.jump(blocks[i + 1] ?? end);
      }
    });
    this.at = end;
  }

  // Expressions

  expression(node) {
    const outer = this.node;
    this.node = node;
    const value = this.translateExpression(node);
    this.node = outer;
    return value;
  }

  /** The kind the compiler gives an expression, for a value of unknown kind. */
  typed(node, value) {
    return this.as(value, this.low.kind(this.checker.getTypeAtLocation(node)));
  }

  translateExpression(node) {
    if (
      ts.isParenthesizedExpression(node) ||
      ts.isAsExpression(node) ||
      ts.isNonNullExpression(node) ||
      ts.isTypeAssertionExpression(node) ||
      ts.isSatisfiesExpression(node)
    ) {
      return this.expression(node.expression);
    }
    if (ts.isNumericLiteral(node)) {
      const n = Number(node.text);
      return Number.isSafeInteger(n) ? { v: { int: n }, kind: "num" } : ANY;
    }
    if (ts.isIdentifier(node)) return this.identifier(node);
    if (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node)) {
      return this.chain(node, () => this.access(node));
    }
    if (ts.isCallExpression(node)) return this.chain(node, () => this.call(node));
    if (ts.isBinaryExpression(node)) return this.binary(node);
    if (ts.isPrefixUnaryExpression(node) || ts.isPostfixUnaryExpression(node)) return this.unary(node);
    if (ts.isConditionalExpression(node)) {
      const kind = this.low.kind(this.checker.getTypeAtLocation(node));
      const test = this.truth(node.condition);
      return this.pick(
        test,
        kind,
        () => this.expression(node.whenTrue),
        () => this.expression(node.whenFalse),
      );
    }
    if (ts.isObjectLiteralExpression(node)) return this.literal(node);
    if (ts.isNewExpression(node)) return this.construct(node);
    if (ts.isArrayLiteralExpression(node)) {
      for (const part of node.elements) {
        if (ts.isOmittedExpression(part)) continue;
        this.escape(this.expression(ts.isSpreadElement(part) ? part.expression : part));
      }
      return this.object();
    }
    if (ts.isTemplateExpression(node)) {
      for (const span of node.templateSpans) this.escape(this.expression(span.expression));
      return this.object();
    }
    if (ts.isTypeOfExpression(node) || ts.isVoidExpression(node)) {
      this.expression(node.expression);
      return ts.isVoidExpression(node) ? this.nothing() : this.object();
    }
    if (ts.isFunctionExpression(node) || ts.isArrowFunction(node)) return this.closure(node);
    switch (node.kind) {
      case ts.SyntaxKind.TrueKeyword:
        return { v: true, kind: "bool" };
      case ts.SyntaxKind.FalseKeyword:
        return { v: false, kind: "bool" };
      case ts.SyntaxKind.NullKeyword:
        return this.nothing();
      case ts.SyntaxKind.ThisKeyword:
        if (!this.host) throw new Unsupported("this is used outside of a class");
        return { v: "this", kind: "ref" };
      case ts.SyntaxKind.StringLiteral:
      case ts.SyntaxKind.NoSubstitutionTemplateLiteral:
      case ts.SyntaxKind.RegularExpressionLiteral:
        return this.object();
      case ts.SyntaxKind.BigIntLiteral:
        return this.object();
      case ts.SyntaxKind.AwaitExpression:
        throw new Unsupported("await lets other calls run");
      default:
        throw new Unsupported(`cannot translate ${ts.SyntaxKind[node.kind]}`);
    }
  }

  symbolType(symbol, at) {
    return this.checker.getTypeOfSymbolAtLocation(symbol, at);
  }

  identifier(node) {
    if (node.text === "undefined") return this.nothing();
    let symbol = this.checker.getSymbolAtLocation(node);
    if (ts.isShorthandPropertyAssignment(node.parent)) {
      symbol = this.checker.getShorthandAssignmentValueSymbol(node.parent);
    }
    const local = this.locals.get(symbol);
    if (local) {
      // Later parts of the expression can change the variable.
      const now = this.value("let", { value: local.reg });
      return this.narrowed(node, { v: now, kind: local.kind });
    }
    if (node.text === "arguments" || node.text === "eval") {
      throw new Unsupported(`${node.text} is used`);
    }
    if (symbol?.flags & ts.SymbolFlags.Alias) symbol = this.checker.getAliasedSymbol(symbol);
    this.data(symbol, node);
    return this.constant(symbol?.valueDeclaration) ?? this.typed(node, ANY);
  }

  /** Functions of the project can change something when a library calls them. */
  data(symbol, node) {
    const code = symbol?.valueDeclaration && !this.library(symbol.valueDeclaration);
    if (!code) return;
    const { Accessor, Method } = ts.SymbolFlags;
    if (symbol.flags & (Accessor | Method)) {
      throw new Unsupported(`${symbol.name} is used as a value`);
    }
    if (ts.isFunctionDeclaration(symbol.valueDeclaration)) this.closure(symbol.valueDeclaration);
    else if (this.isFunction(node) && !this.locals.has(symbol)) {
      throw new Unsupported(`${symbol.name} is a function value`);
    }
  }

  isFunction(node) {
    const type = this.checker.getNonNullableType(this.checker.getTypeAtLocation(node));
    return type.getCallSignatures().length > 0;
  }

  /** The value of `const N = 10`, a readonly field or an enum member. */
  constant(decl) {
    if (!decl) return undefined;
    if (ts.isEnumMember(decl)) {
      const value = this.checker.getConstantValue(decl);
      return Number.isSafeInteger(value) ? { v: { int: value }, kind: "num" } : undefined;
    }
    const fixed =
      (ts.isVariableDeclaration(decl) && decl.parent.flags & ts.NodeFlags.Const) ||
      (ts.isPropertyDeclaration(decl) &&
        ts.getCombinedModifierFlags(decl) & ts.ModifierFlags.Readonly &&
        !assignedLater(decl));
    const simple = (node) =>
      ts.isNumericLiteral(node) ||
      node.kind === ts.SyntaxKind.TrueKeyword ||
      node.kind === ts.SyntaxKind.FalseKeyword ||
      ts.isIdentifier(node) ||
      ts.isPropertyAccessExpression(node) ||
      ((ts.isParenthesizedExpression(node) || ts.isAsExpression(node)) && simple(node.expression)) ||
      (ts.isPrefixUnaryExpression(node) && !isUpdate(node) && simple(node.operand)) ||
      (ts.isBinaryExpression(node) &&
        !ts.isAssignmentExpression(node) &&
        simple(node.left) &&
        simple(node.right));
    if (!fixed || !decl.initializer || !simple(decl.initializer)) return undefined;
    if (this.low.kind(this.checker.getTypeAtLocation(decl)) === "ref") return undefined;
    // A module can only use constants above, so this ends.
    return this.expression(decl.initializer);
  }

  /** A value of a type such as `number | undefined` after a check. */
  narrowed(node, value) {
    if (value.kind !== "ref") return value;
    return this.typed(node, value);
  }

  /** `a?.b` is undefined if `a` is null, and the rest of the chain is skipped. */
  chain(node, part) {
    if (!(node.flags & ts.NodeFlags.OptionalChain)) return part();
    const inner = node.parent.flags & ts.NodeFlags.OptionalChain && node.parent.expression === node;
    if (inner && this.skip) return part();
    const outer = this.skip;
    const [skip, end] = [this.newBlock(), this.newBlock()];
    this.skip = { block: skip };
    const kind = this.low.kind(this.checker.getTypeAtLocation(node));
    const to = `$${this.registers++}`;
    this.op("let", { to, value: this.as(part(), kind).v });
    this.jump(end);
    this.skip = outer;
    this.at = skip;
    this.op("let", { to, value: this.as(this.nothing(), kind).v });
    this.start(end);
    return { v: to, kind };
  }

  /** The object of `a.b`, `a[b]` or `a.b()`. */
  receiver(node) {
    const value = this.as(this.expression(node.expression), "ref");
    if (node.questionDotToken) {
      const next = this.newBlock();
      this.branch(this.test("eq", value.v, NULL).v, this.skip.block, next);
      this.at = next;
    }
    return value;
  }

  /** The property that `a.b` or `a["b"]` names. */
  property(node) {
    let symbol;
    if (ts.isPropertyAccessExpression(node)) symbol = this.checker.getSymbolAtLocation(node.name);
    else if (ts.isStringLiteralLike(node.argumentExpression)) {
      const type = this.checker.getTypeAtLocation(node.expression);
      symbol = type.getProperty(node.argumentExpression.text);
    }
    const own = node.expression.kind === ts.SyntaxKind.ThisKeyword && this.host;
    return (own && symbol && this.host.getProperty(symbol.name)) || symbol;
  }

  access(node) {
    const symbol = this.property(node);
    const constant = this.constant(symbol?.valueDeclaration);
    // Finding any other object can have an effect, or fail.
    const direct = node.expression.kind === ts.SyntaxKind.ThisKeyword || !ownedByObject(symbol);
    if (constant && direct) return constant;
    if (node.expression.kind === ts.SyntaxKind.SuperKeyword) throw new Unsupported("super is read");
    const of = this.receiver(node);
    if (!symbol) {
      if (ts.isElementAccessExpression(node)) this.escape(this.expression(node.argumentExpression));
      this.needsList(node);
      return this.typed(node, ANY);
    }
    const accessor = this.accessor(node, symbol, ts.isGetAccessorDeclaration);
    if (accessor) return this.enter(accessor.decl, accessor.host, of, []);
    this.data(symbol, node);
    const stored = this.read(of, symbol, this.declared(node, symbol));
    return constant ?? this.narrowed(node, stored);
  }

  /** The type a property is stored with, before any check of its value. */
  declared(node, symbol) {
    const type = this.checker.getTypeAtLocation(node.expression);
    const own = this.checker.getNonNullableType(type).getProperty(symbol.name) ?? symbol;
    return this.checker.getTypeOfSymbol(own);
  }

  read(of, symbol, type) {
    const kind = this.low.kind(type);
    const field = { of: of.v, field: fieldName(symbol), type: kind };
    return { v: this.value("get", field), kind };
  }

  /** `a[i]` of an array or a dictionary can name any element. */
  needsList(node) {
    const type = this.checker.getNonNullableType(this.checker.getTypeAtLocation(node.expression));
    const key = ts.isElementAccessExpression(node) && node.argumentExpression;
    const listed =
      this.checker.isArrayType(type) ||
      this.checker.isTupleType(type) ||
      (type.flags & ts.TypeFlags.StringLike) !== 0 ||
      (!type.getSymbol()?.valueDeclaration && this.checker.getIndexInfosOfType(type).length > 0) ||
      this.library(type.getSymbol()?.declarations?.[0]);
    if (!key || !listed) throw new Unsupported(`cannot tell which property ${node.getText()} is`);
  }

  library(decl) {
    return decl !== undefined && this.low.outside(decl.getSourceFile());
  }

  /** The getter or setter behind a property, if there is one. */
  accessor(node, symbol, wanted) {
    if (!(symbol.flags & ts.SymbolFlags.Accessor)) return undefined;
    const found = this.resolve(node, symbol);
    const parts = found.symbol.declarations ?? [];
    const decl = parts.find((d) => wanted(d) && d.body);
    if (!decl) throw new Unsupported(`cannot find the code of ${node.getText()}`);
    return { decl, host: found.host };
  }

  /** The member that runs, which depends on the class of the object. */
  resolve(node, symbol) {
    const target = node.expression;
    if (target.kind === ts.SyntaxKind.SuperKeyword) return { symbol, host: this.host };
    if (target.kind === ts.SyntaxKind.ThisKeyword && this.host) {
      return { symbol: this.host.getProperty(symbol.name) ?? symbol, host: this.host };
    }
    const type = this.checker.getNonNullableType(this.checker.getTypeAtLocation(target));
    const owner = type.getSymbol();
    const overrides = (parent) =>
      (this.low.children.get(parent) ?? []).some((child) => {
        const own = this.checker.getSymbolAtLocation(child.name ?? child) ?? child.symbol;
        const same = child.members.some((m) => m.name && m.name.getText() === node.name?.getText());
        return same || overrides(own);
      });
    const chosen = !owner || !(owner.flags & ts.SymbolFlags.Class) || overrides(owner);
    if (chosen) throw new Unsupported(`${node.getText()} is chosen at run time`);
    this.assume(`every ${owner.name} is made by that class, and not a similar object`);
    return { symbol, host: type };
  }

  // Calls

  call(node) {
    const callee = skipParentheses(node.expression);
    if (callee.kind === ts.SyntaxKind.SuperKeyword || callee.kind === ts.SyntaxKind.ImportKeyword) {
      throw new Unsupported(`cannot translate a call of ${callee.getText()}`);
    }
    if (ts.isIdentifier(callee)) {
      let symbol = this.checker.getSymbolAtLocation(callee);
      if (symbol && this.locals.has(symbol)) throw new Unsupported(`${callee.text} is a function value`);
      if (symbol?.flags & ts.SymbolFlags.Alias) symbol = this.checker.getAliasedSymbol(symbol);
      return this.follow(node, callee, symbol?.valueDeclaration ?? symbol?.declarations?.[0]);
    }
    if (!ts.isPropertyAccessExpression(callee)) throw new Unsupported("a function value is called");
    let symbol = this.checker.getSymbolAtLocation(callee.name);
    if (symbol?.flags & ts.SymbolFlags.Alias) symbol = this.checker.getAliasedSymbol(symbol);
    const decl = symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    if (!decl) throw new Unsupported(`cannot find the code of ${callee.getText()}`);
    // A function of a module that was imported as a whole.
    if (ts.isFunctionDeclaration(decl) || ts.isVariableDeclaration(decl)) {
      return this.follow(node, callee, decl);
    }
    if (this.library(decl)) return this.known(node, callee, decl);
    const statics = ts.getCombinedModifierFlags(decl) & ts.ModifierFlags.Static;
    if (statics) {
      if (!callable(decl)?.body) throw new Unsupported(`${callee.getText()} is chosen at run time`);
      return this.enter(callable(decl), undefined, undefined, this.arguments(node));
    }
    const of =
      callee.expression.kind === ts.SyntaxKind.SuperKeyword
        ? { v: "this", kind: "ref" }
        : this.receiver(callee);
    const found = this.resolve(callee, symbol);
    const member = found.symbol.valueDeclaration;
    const code = member && callable(member);
    if (!code?.body) throw new Unsupported(`${callee.getText()} is chosen at run time`);
    this.keeps(member, callee);
    return this.enter(code, found.host, of, this.arguments(node));
  }

  /** `take = () => ...` could get another function later. */
  keeps(member, callee) {
    const readonly = ts.getCombinedModifierFlags(member) & ts.ModifierFlags.Readonly;
    if (ts.isPropertyDeclaration(member) && !readonly) {
      this.assume(`${callee.name.getText()} keeps the function it starts with`);
    }
  }

  follow(node, callee, decl) {
    if (!decl) throw new Unsupported(`cannot find the code of ${callee.getText()}`);
    if (this.library(decl)) return this.known(node, callee, decl);
    const code = callable(decl);
    const top = ts.isVariableDeclaration(decl) ? decl.parent.parent.parent : decl.parent;
    const fixed = !ts.isVariableDeclaration(decl) || decl.parent.flags & ts.NodeFlags.Const;
    if (!code?.body || !fixed || !ts.isSourceFile(top)) {
      throw new Unsupported(`${callee.getText()} is a function value`);
    }
    return this.enter(code, undefined, undefined, this.arguments(node));
  }

  arguments(node) {
    return node.arguments.map((arg) => {
      if (ts.isSpreadElement(arg)) throw new Unsupported("arguments are spread");
      return { value: this.expression(arg), type: this.checker.getTypeAtLocation(arg) };
    });
  }

  /** Call a function of the project. */
  enter(decl, host, of, args) {
    const values = of ? [of.v] : [];
    let count = 0;
    for (const [i, param] of decl.parameters.entries()) {
      if (param.dotDotDotToken) {
        for (const arg of args.slice(i)) this.escape(arg.value);
        count = args.length;
        break;
      }
      if (i >= args.length) break;
      count++;
      const { value, type } = args[i];
      const maybe = type.isUnion() ? type.types : [type];
      const absent = ts.TypeFlags.Undefined | ts.TypeFlags.Any | ts.TypeFlags.Unknown;
      if (param.initializer && maybe.some((t) => t.flags & absent)) {
        throw new Unsupported(`the argument ${param.name.getText()} may be undefined`);
      }
      values.push(this.as(value, this.low.kind(this.checker.getTypeAtLocation(param))).v);
    }
    if (ts.getCombinedModifierFlags(decl) & ts.ModifierFlags.Async) {
      throw new Unsupported("an async function is called");
    }
    const id = this.low.request(decl, host, count);
    const signature = this.checker.getSignatureFromDeclaration(decl);
    const kind = this.low.kind(this.checker.getReturnTypeOfSignature(signature));
    return { v: this.value("call", { function: id, args: values }), kind };
  }

  /** Call a function of a library, or of the language. */
  known(node, callee, decl) {
    const name = callee.getText();
    const numbers = () => {
      const args = this.arguments(node).map((a) => a.value);
      return args.length && args.every((a) => a.kind === "num") ? args : undefined;
    };
    if (/^Math\.(max|min|abs|floor|ceil|round|trunc)$/.test(name)) {
      const args = numbers();
      if (!args) return ANY;
      const [first, ...rest] = args;
      if (name === "Math.abs") {
        const low = this.test("lt", first.v, { int: 0 }).v;
        const minus = () => ({ v: this.value("sub", { type: "num", args: [{ int: 0 }, first.v] }), kind: "num" });
        return this.pick(low, "num", minus, () => first);
      }
      if (!/max|min/.test(name)) return first;
      return rest.reduce((a, b) => {
        const test = this.test(name === "Math.max" ? "ge" : "le", a.v, b.v).v;
        return this.pick(test, "num", () => a, () => b);
      }, first);
    }
    if (/^(Number\.)?(isInteger|isSafeInteger|isFinite|isNaN)$/.test(name)) {
      // Known numbers are whole, and the prover rejects those above 2^53.
      return numbers() ? { v: !name.endsWith("NaN"), kind: "bool" } : this.unknown("bool");
    }
    if (name === "Boolean" && node.arguments.length === 1) {
      return { v: this.truth(node.arguments[0]), kind: "bool" };
    }
    if (ts.isPropertyAccessExpression(callee)) this.escape(this.receiver(callee));
    for (const arg of node.arguments) {
      this.escape(this.expression(ts.isSpreadElement(arg) ? arg.expression : arg));
    }
    const owner = decl.parent?.name?.getText();
    const own = decl.name?.getText() ?? name;
    const full = owner ? `${own} of ${owner}` : own;
    if (name.startsWith("console.")) this.assume("logging to the console changes nothing");
    else if (this.catch === undefined) this.assume(`${full} does not throw or change the object`);
    else {
      this.assume(`${full} does not change the object`);
      this.choose(this.unknown("bool").v, () => this.end("fail", { why: "throw" }));
    }
    return this.typed(node, ANY);
  }

  construct(node) {
    for (const arg of node.arguments ?? []) {
      this.escape(this.expression(ts.isSpreadElement(arg) ? arg.expression : arg));
    }
    const symbol = this.checker.getTypeAtLocation(node).getSymbol();
    if (!this.library(symbol?.declarations?.[0])) {
      this.assume(`the constructor of ${node.expression.getText()} does not throw or change the object`);
    }
    return this.object();
  }

  literal(node) {
    const parts = node.properties;
    const plain = parts.every(
      (p) =>
        (ts.isPropertyAssignment(p) && (ts.isIdentifier(p.name) || ts.isStringLiteral(p.name))) ||
        ts.isShorthandPropertyAssignment(p),
    );
    if (!plain) {
      for (const part of parts) {
        if (ts.isSpreadAssignment(part)) this.contents(part.expression);
        else if (ts.isShorthandPropertyAssignment(part)) this.escape(this.expression(part.name));
        else if (ts.isPropertyAssignment(part)) this.escape(this.expression(part.initializer));
        else throw new Unsupported("an object has its own methods");
      }
      return this.object();
    }
    const of = this.value("new");
    for (const part of parts) {
      const from = ts.isPropertyAssignment(part) ? part.initializer : part.name;
      const type = this.checker.getTypeOfSymbol(this.checker.getSymbolAtLocation(part.name));
      const kind = this.low.kind(type);
      const value = this.as(this.expression(from), kind).v;
      this.op("put", { of, field: part.name.text, type: kind, value });
    }
    return { v: of, kind: "ref" };
  }

  /** `...a` copies the properties of `a`, which stays where it is. */
  contents(node) {
    const type = this.checker.getTypeAtLocation(node);
    for (const property of this.checker.getPropertiesOfType(type)) {
      const kind = this.low.kind(this.checker.getTypeOfSymbol(property));
      if (kind === "ref" && node.kind !== ts.SyntaxKind.ThisKeyword) {
        this.escape(this.expression(node));
        return;
      }
    }
    if (node.kind !== ts.SyntaxKind.ThisKeyword) this.expression(node);
  }

  /** A function value is allowed if calling it changes nothing. */
  closure(node) {
    const inner = (symbol) =>
      symbol?.declarations?.some((d) => d.pos >= node.pos && d.end <= node.end);
    const root = (target) => {
      const at = skipParentheses(target);
      return ts.isIdentifier(at) && inner(this.checker.getSymbolAtLocation(at));
    };
    const refuse = (what) => {
      throw new Unsupported(`a function value ${what}`);
    };
    const taken = new Map();
    const visit = (part) => {
      if (ts.isAssignmentExpression(part) && !root(part.left)) refuse("assigns to something outside");
      if (isUpdate(part) && !root(part.operand)) refuse("assigns to something outside");
      if (ts.isDeleteExpression(part)) refuse("deletes a property");
      if (ts.isAwaitExpression(part) || ts.isYieldExpression(part)) refuse("waits");
      if (ts.isNewExpression(part)) refuse("creates an object");
      if (part.kind === ts.SyntaxKind.ThisKeyword && !ts.isPropertyAccessExpression(part.parent)) {
        refuse("passes this on");
      }
      if (ts.isCallExpression(part)) {
        const signature = this.checker.getResolvedSignature(part);
        const callee = skipParentheses(part.expression);
        const own = ts.isPropertyAccessExpression(callee) && callee.expression.kind === ts.SyntaxKind.ThisKeyword;
        if (!this.library(signature?.declaration) || own) refuse(`calls ${part.expression.getText()}`);
      }
      if (ts.isPropertyAccessExpression(part)) {
        const symbol = this.checker.getSymbolAtLocation(part.name);
        if (symbol?.flags & ts.SymbolFlags.Accessor) refuse(`uses the accessor ${part.name.text}`);
      }
      if (ts.isIdentifier(part)) {
        const symbol = this.checker.getSymbolAtLocation(part);
        const local = this.locals.get(symbol);
        if (local?.kind === "ref") taken.set(symbol, local);
      }
      ts.forEachChild(part, visit);
    };
    visit(node.body);
    for (const { reg } of taken.values()) this.escape({ v: reg, kind: "ref" });
    return this.object();
  }

  // Operators

  unary(node) {
    if (isUpdate(node)) {
      const plus = node.operator === ts.SyntaxKind.PlusPlusToken;
      return this.update(node.operand, (old) => {
        const value = this.arithmetic(plus ? "add" : "sub", old, { v: { int: 1 }, kind: "num" });
        return { value, result: ts.isPrefixUnaryExpression(node) ? value : old };
      });
    }
    const value = this.expression(node.operand);
    switch (node.operator) {
      case ts.SyntaxKind.ExclamationToken:
        return this.not(this.truthy(value, this.checker.getTypeAtLocation(node.operand)));
      case ts.SyntaxKind.MinusToken:
        return this.arithmetic("sub", { v: { int: 0 }, kind: "num" }, value);
      case ts.SyntaxKind.PlusToken:
        return value.kind === "num" ? value : ANY;
      default:
        return ANY;
    }
  }

  arithmetic(op, a, b) {
    if (a.kind !== "num" || b.kind !== "num") return ANY;
    return { v: this.value(op, { type: "num", args: [a.v, b.v] }), kind: "num" };
  }

  equal(a, left, b, right, strict) {
    if (a.kind === b.kind && (a.kind === "num" || a.kind === "bool")) return this.test("eq", a.v, b.v);
    if (a.kind !== "ref" || b.kind !== "ref") return this.unknown("bool");
    const { Null, Undefined, Any, Unknown } = ts.TypeFlags;
    const flags = (type) => (type.isUnion() ? type.types : [type]).map((t) => t.flags);
    const [x, y] = [flags(left), flags(right)];
    const absent = (list) => list.filter((f) => f & (Null | Undefined));
    if (absent(x).length === x.length || absent(y).length === y.length) {
      // Null and undefined are one value in the proof.
      const all = [...x, ...y];
      const mixed = all.some((f) => f & Null) && all.some((f) => f & Undefined);
      const open = all.some((f) => f & (Any | Unknown));
      return strict && (mixed || open) ? this.unknown("bool") : this.test("eq", a.v, b.v);
    }
    const either = strict && absent(x).length > 0 && absent(y).length > 0;
    return this.low.objects(left) && this.low.objects(right) && !either
      ? this.test("eq", a.v, b.v)
      : this.unknown("bool");
  }

  binary(node) {
    const { left, right } = node;
    const kind = node.operatorToken.kind;
    const K = ts.SyntaxKind;
    if (kind === K.CommaToken) {
      this.expression(left);
      return this.expression(right);
    }
    if ([K.AmpersandAmpersandToken, K.BarBarToken, K.QuestionQuestionToken].includes(kind)) {
      return this.logical(node, this.expression(left), kind, this.low.kind(this.checker.getTypeAtLocation(node)));
    }
    if (kind === K.EqualsToken) {
      if (ts.isArrayLiteralExpression(left) || ts.isObjectLiteralExpression(left)) {
        throw new Unsupported("assigns to a pattern");
      }
      return this.update(left, undefined, () => this.expression(right));
    }
    if (kind >= K.FirstCompoundAssignment && kind <= K.LastCompoundAssignment) {
      return this.compound(node, kind);
    }
    const [a, b] = [this.expression(left), this.expression(right)];
    this.node = node;
    const compare = {
      [K.LessThanToken]: "lt",
      [K.LessThanEqualsToken]: "le",
      [K.GreaterThanToken]: "gt",
      [K.GreaterThanEqualsToken]: "ge",
    }[kind];
    if (compare) {
      return a.kind === "num" && b.kind === "num" ? this.test(compare, a.v, b.v) : this.unknown("bool");
    }
    const strict = kind === K.EqualsEqualsEqualsToken || kind === K.ExclamationEqualsEqualsToken;
    if (strict || kind === K.EqualsEqualsToken || kind === K.ExclamationEqualsToken) {
      const types = [left, right].map((n) => this.checker.getTypeAtLocation(n));
      const known = this.typeTest(left, right);
      const same = known ?? this.equal(a, types[0], b, types[1], strict);
      const wanted = kind === K.EqualsEqualsEqualsToken || kind === K.EqualsEqualsToken;
      return wanted ? same : this.not(same);
    }
    if (kind === K.InstanceOfKeyword || kind === K.InKeyword) return this.unknown("bool");
    return this.math(kind, a, b);
  }

  /** `typeof x === "number"`, where the proof knows that x is a number. */
  typeTest(left, right) {
    if (!ts.isTypeOfExpression(left) || !ts.isStringLiteralLike(right)) return undefined;
    const kind = this.low.kind(this.checker.getTypeAtLocation(left.expression));
    const name = { num: "number", bool: "boolean" }[kind];
    return name && { v: name === right.text, kind: "bool" };
  }

  math(kind, a, b) {
    const name = Object.keys(MATH).find((n) => ts.SyntaxKind[`${n}Token`] === kind);
    if (name) {
      const value = this.arithmetic(MATH[name], a, b);
      // Something with a text gives a text.
      return value.kind === "any" && name === "Plus" && a.kind !== "any" && b.kind !== "any"
        ? this.object()
        : value;
    }
    return ANY;
  }

  /** `a && b`, `a || b` or `a ?? b`, where `a` was evaluated. */
  logical(node, value, kind, result) {
    const type = this.checker.getTypeAtLocation(node.left);
    const K = ts.SyntaxKind;
    const other = () => this.expression(node.right);
    if (kind === K.QuestionQuestionToken || kind === K.QuestionQuestionEqualsToken) {
      if (value.kind === "num" || value.kind === "bool") return this.as(value, result);
      const absent = value.kind === "ref" ? this.test("eq", value.v, NULL) : this.unknown("bool");
      return this.pick(absent.v, result, other, () => value);
    }
    const test = this.truthy(value, type).v;
    const and = kind === K.AmpersandAmpersandToken || kind === K.AmpersandAmpersandEqualsToken;
    return this.pick(test, result, and ? other : () => value, and ? () => value : other);
  }

  compound(node, kind) {
    const K = ts.SyntaxKind;
    const logical = [
      K.AmpersandAmpersandEqualsToken,
      K.BarBarEqualsToken,
      K.QuestionQuestionEqualsToken,
    ].includes(kind);
    if (logical) {
      return this.update(node.left, (old) => {
        const result = this.low.kind(this.checker.getTypeAtLocation(node.left));
        const value = this.logical(node, old, kind, result);
        return { value, result: value };
      });
    }
    const plain = { [K.PlusEqualsToken]: K.PlusToken, [K.MinusEqualsToken]: K.MinusToken, [K.AsteriskEqualsToken]: K.AsteriskToken }[kind];
    return this.update(node.left, (old) => {
      const right = this.expression(node.right);
      const value = plain ? this.math(plain, old, right) : ANY;
      return { value, result: value };
    });
  }

  /**
   * Assign to a variable or a property. `change` gets the old value, and
   * `fresh` gives a value that does not need it.
   */
  update(target, change, fresh) {
    const at = skipParentheses(target);
    const run = (read, write) => {
      const { value, result } = change ? change(read()) : both(fresh());
      write(value);
      return result;
    };
    if (ts.isIdentifier(at)) {
      const local = this.locals.get(this.checker.getSymbolAtLocation(at));
      if (!local) {
        // A variable of the module. Its value is unknown when it is read.
        return run(() => this.typed(at, ANY), (value) => this.escape(value));
      }
      return run(
        () => {
          // `n++` gives the value before the change.
          const old = this.value("let", { value: local.reg });
          return this.narrowed(at, { v: old, kind: local.kind });
        },
        (value) => this.op("let", { to: local.reg, value: this.as(value, local.kind).v }),
      );
    }
    if (!ts.isPropertyAccessExpression(at) && !ts.isElementAccessExpression(at)) {
      throw new Unsupported(`cannot assign to ${at.getText()}`);
    }
    if (at.expression.kind === ts.SyntaxKind.SuperKeyword) throw new Unsupported("super is assigned");
    const symbol = this.property(at);
    const of = this.receiver(at);
    if (!symbol) {
      this.needsList(at);
      this.escape(this.expression(at.argumentExpression));
      return run(() => this.typed(at, ANY), (value) => this.escape(value));
    }
    const setter = this.accessor(at, symbol, ts.isSetAccessorDeclaration);
    if (setter) {
      const type = this.checker.getTypeAtLocation(at);
      return run(
        () => this.expression(at),
        (value) => this.enter(setter.decl, setter.host, of, [{ value, type }]),
      );
    }
    const declared = this.declared(at, symbol);
    const kind = this.low.kind(declared);
    return run(
      () => this.narrowed(at, this.read(of, symbol, declared)),
      (value) => {
        const stored = this.escape(this.as(value, kind));
        this.op("put", { of: of.v, field: fieldName(symbol), type: kind, value: stored.v });
      },
    );
  }
}

const both = (value) => ({ value, result: value });

/** Whether each object has the property, unlike a static field or an enum member. */
function ownedByObject(symbol) {
  const decl = symbol?.valueDeclaration;
  return (
    decl !== undefined &&
    ts.isPropertyDeclaration(decl) &&
    !(ts.getCombinedModifierFlags(decl) & ts.ModifierFlags.Static)
  );
}

/** Whether a constructor gives a readonly field another value. */
function assignedLater(decl) {
  const visit = (node) =>
    (ts.isAssignmentExpression(node) && node.left.getText().endsWith(decl.name.getText())) ||
    ts.forEachChild(node, visit);
  return decl.parent.members.some((m) => ts.isConstructorDeclaration(m) && visit(m));
}

function skipParentheses(node) {
  while (ts.isParenthesizedExpression(node) || ts.isNonNullExpression(node) || ts.isAsExpression(node)) {
    node = node.expression;
  }
  return node;
}

/** `++n`, `n++`, `--n` or `n--`. */
function isUpdate(node) {
  return (
    (ts.isPrefixUnaryExpression(node) || ts.isPostfixUnaryExpression(node)) &&
    (node.operator === ts.SyntaxKind.PlusPlusToken || node.operator === ts.SyntaxKind.MinusMinusToken)
  );
}

function main([given, type, method, ...rest]) {
  if (!method || rest.length) throw new Error("usage: lower.cjs <file.ts> <class> <method>");
  const file = fs.realpathSync(given);
  ts = compiler(file);
  if (typeof ts.createProgram !== "function") {
    throw new Error(`TypeScript ${ts.version} has no compiler API for JavaScript. Use version 5 or 6`);
  }
  const { program, root } = load(file);
  const flow = new Lowering(program, root).lower(file, type, method);
  process.stdout.write(`${JSON.stringify(flow)}\n`);
}

try {
  main(process.argv.slice(2));
} catch (error) {
  process.stderr.write(`${process.env.LUCID_DEBUG ? error.stack : error.message}\n`);
  process.exitCode = 1;
}
