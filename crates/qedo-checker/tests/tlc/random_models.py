"""Writes random Qedo models that use most of the language.

`model(seed)` gives the text of a model. A third of them have one rule about
whole runs, the others have some about states and steps. A quarter of them give
many of their expressions a name with `def`. `Pair(seed, name)` gives a model
and one that refines it, or nearly does. The same seed always gives the same
model. `export_check.py` compares what Qedo and TLC say.
"""
import random
import re


class Ty:
    """A type: `text` as written, `kind`, and what it is made of."""

    def __init__(self, kind, text, *of):
        self.kind, self.text, self.of = kind, text, of

    def __eq__(self, other):
        return isinstance(other, Ty) and self.text == other.text

    def __hash__(self):
        return hash(self.text)


BOOL = Ty("bool", "bool")
INT = Ty("int", "int")

# Stands for a definition's call of itself while its text is being made.
AGAIN = "AGAIN"


def between(lo, hi):
    return Ty("range", f"{lo}..{hi}", lo, hi)


def optional(t):
    return Ty("optional", f"{t.text} or none", t)


def set_of(t):
    return Ty("set", f"set of {t.text}", t)


def list_of(t, n):
    return Ty("list", f"list of {t.text} max {n}", t, n)


def map_of(k, v):
    return Ty("map", f"map {k.text} to {v.text}", k, v)


def pair(a, b):
    return Ty("tuple", f"({a.text}, {b.text})", a, b)


def numeric(t):
    return t.kind in ("range", "int")


class Scope:
    """What an expression can read, and what a step can change."""

    def __init__(self, reads, writes=(), me=None):
        self.reads, self.writes, self.me = list(reads), list(writes), me

    def plus(self, name, ty):
        return Scope(self.reads + [(name, ty)], self.writes, self.me)


class Model:
    def __init__(self, seed):
        self.r = random.Random(seed)
        self.live = seed % 3 == 0
        # Nothing has to happen, so a run may stop anywhere.
        self.lazy = self.live and self.often(20)
        self.out = []
        self.names = 0
        self.unused = 0
        self.globals = []
        self.actors = []
        self.channels = []
        self.pools = []
        self.defs = []
        self.events = []
        self.actions = []
        self.settings = []
        # Definitions with parameters, of the model and of the current actor.
        self.outlines = seed % 4 == 1
        self.ends = seed % 4 == 3
        self.shared, self.shared_defs = [], []
        self.current, self.own, self.own_defs = None, [], []
        self.inside = 0
        # Only rules and what belongs to them may look into a channel.
        self.looks = False
        # Only rules may ask what is `enabled`, and those of monitors may not.
        self.asks = False
        self.build()

    # Choosing.

    def often(self, percent):
        return self.r.random() * 100 < percent

    def one(self, xs):
        return self.r.choice(list(xs))

    def fresh(self, base):
        self.names += 1
        return f"{base}{self.names}"

    def local(self, base, scope):
        """A name for one expression or block, often used before elsewhere."""
        # The second ones are names that the export takes itself.
        names = "ijk" if self.often(80) else ["x", "q", "s", "t", "ks", "msg", "new", "test", "to"]
        free = [n for n in names if n not in (r[0] for r in scope.reads)]
        return self.one(free) if free and self.often(60) else self.fresh(base)

    # Types.

    def small(self):
        """A type with a few plain values."""
        r = self.r.random()
        if r < 0.4:
            lo = self.one([0, 0, 0, 1, -1])
            return between(lo, lo + self.one([1, 1, 2]))
        if r < 0.55:
            return BOOL
        refs = [a["ref"] for a in self.actors if a["ref"]]
        if r < 0.65 and refs:
            return self.one(refs)
        return self.enum

    def type(self):
        r = self.r.random()
        if r < 0.55:
            return self.small()
        if r < 0.65:
            return optional(self.small())
        if r < 0.75:
            return set_of(self.small())
        if r < 0.83:
            return list_of(self.small(), self.one([1, 2]))
        if r < 0.9:
            return map_of(self.key(), self.small())
        if r < 0.92:
            return map_of(self.key(), map_of(self.key(), self.small()))
        if r < 0.95:
            return pair(self.small(), self.small())
        return self.one([self.record, optional(self.record), self.union, optional(self.union)])

    def key(self):
        while True:
            t = self.small()
            if t.kind != "optional":
                return t

    # Values and expressions.

    def values(self, t):
        """Every value of a plain type."""
        if t.kind == "range":
            return [str(n) for n in range(t.of[0], t.of[1] + 1)]
        if t.kind == "bool":
            return ["true", "false"]
        return list(t.of)

    def literal(self, t):
        k = t.kind
        if k == "int":
            return str(self.one([0, 1, 2, -1]))
        if k in ("range", "bool", "names", "ref"):
            return self.one(self.values(t))
        if k == "optional":
            return "none" if self.often(50) else self.literal(t.of[0])
        if k == "set":
            some = [v for v in self.values(t.of[0]) if self.often(40)]
            return "{" + ", ".join(some) + "}"
        if k == "list":
            n = self.r.randint(0, t.of[1])
            return "[" + ", ".join(self.literal(t.of[0]) for _ in range(n)) + "]"
        if k == "map":
            of = [f"{v}: {self.literal(t.of[1])}" for v in self.values(t.of[0])]
            return "{" + ", ".join(of) + "}"
        if k == "tuple":
            return "(" + ", ".join(self.literal(x) for x in t.of) + ")"
        if k == "record":
            return self.fields(t.text, t.of, self.literal)
        name, fields = self.one(t.of)
        return self.fields(name, fields, self.literal, "()") if fields else name

    def fields(self, name, fields, value, ends=" {}"):
        inside = ", ".join(f"{f}: {value(t)}" for f, t in fields)
        return f"{name}{ends[:-1]} {inside} {ends[-1]}" if ends[0] == " " else f"{name}({inside})"

    def reading(self, scope, want):
        """Paths of a readable type, through maps, records and tuples."""
        found = []
        for name, t in scope.reads:
            if want(t):
                found.append(name)
            if t.kind == "map" and want(t.of[1]) and self.often(60):
                found.append(f"{name}[{self.index(t.of[0], scope)}]")
            if t.kind == "record":
                found += [f"{name}.{f}" for f, u in t.of if want(u)]
            if t.kind == "tuple":
                found += [f"{name}[{i}]" for i, u in enumerate(t.of) if want(u)]
        for a in self.actors:
            for name, t in a["vars"]:
                if want(t) and self.often(40):
                    if a["ref"]:
                        found.append(f"{self.one(a['ref'].of)}.{name}")
                    else:
                        found.append(f"{a['name']}.{name}")
        return found

    def index(self, t, scope):
        """A plain name or value of type `t`."""
        names = [n for n, u in scope.reads if u == t]
        return self.one(names) if names and self.often(60) else self.literal(t)

    def expr(self, t, scope, depth):
        """An expression of type `t`, nearly always within its range."""
        k = t.kind
        if self.outlines and depth > 0 and self.inside < 3:
            some = ("set", "list", "map", "optional", "tuple")
            if self.often(45 if k in some else 20):
                return self.outline(t, scope, depth)
        have = self.reading(scope, lambda u: u == t)
        if have and self.often(45 if depth else 75):
            return self.one(have)
        if depth <= 0:
            if k == "ref" and scope.me == t.text and self.often(50):
                return "me"
            return self.literal(t)
        d = depth - 1
        if k == "ref" and t.of[0].endswith("[1]") and self.often(15):
            # Sometimes there is no such copy, but not where the value may go
            # unused, since TLC does not look at it there.
            n = self.number(scope, 0)
            return f"{t.text}[{n if self.often(20) and not self.unused else f'min(max({n}, 1), {len(t.of)})'}]"
        if self.often(8):
            found = self.picked(scope, lambda u: u == t)
            if found:
                return found
        if self.often(6):
            found = self.chosen(t, scope, d)
            if found:
                return found
        if self.often(5):
            found = self.folded(t, scope, d)
            if found:
                return found
        if self.often(10):
            c = self.bool(scope, d)
            return f"({self.expr(t, scope, d)} if {c} else {self.expr(t, scope, d)})"
        if k == "range":
            lo, hi = t.of
            n = self.number(scope, d)
            if self.often(3):
                return n
            if lo == 0 and self.often(40):
                return f"(({n}) mod {hi + 1})"
            return f"min(max({n}, {lo}), {hi})"
        if k == "int":
            return self.number(scope, d)
        if k == "bool":
            return self.bool(scope, d)
        if k == "optional":
            return "none" if self.often(25) else self.expr(t.of[0], scope, d)
        if k == "set":
            return self.set(t, scope, d)
        if k == "list":
            return self.list(t, scope, d)
        if k == "map":
            key, v = t.of
            x = self.local("k", scope)
            body = self.expr(v, scope.plus(x, key), d)
            return f"(map {x} in {self.domain(key)}: {body})"
        if k == "tuple":
            return "(" + ", ".join(self.expr(x, scope, d) for x in t.of) + ")"
        if k == "record":
            return self.fields(t.text, t.of, lambda u: self.expr(u, scope, d))
        if k == "union":
            name, fields = self.one(t.of)
            if not fields:
                return name
            return self.fields(name, fields, lambda u: self.expr(u, scope, d), "()")
        return self.literal(t)

    def outline(self, t, scope, depth):
        """Calls a definition that gives a `t`: a new one or one from before."""
        own = self.current and scope.me not in (None, "-") and self.often(65)
        known = self.own if own else self.shared
        same = [f for f in known if f[2] == t]
        if same and self.often(45):
            name, params, _ = self.one(same)
            args = [self.expr(u, scope, 0) for _, u in params]
            return f"{name}({', '.join(args)})" if args else name
        # What it can read anyway needs no parameter.
        seen = self.globals + (self.current["vars"] if own else [])
        free = {n: u for n, u in scope.reads if n.isidentifier() and n != AGAIN}
        for n, _ in seen:
            free.pop(n, None)
        some = [(n, u) for n, u in free.items() if self.often(60)][:3]
        name = self.fresh("fn")
        params = [(self.fresh("p") if self.often(70) else n, u) for n, u in some]
        args = [n for n, _ in some]
        reads = seen + params
        if own:
            reads = reads + self.current["vars"] + [s for s in scope.reads if s[0] == "me.id"]
        body = Scope(reads, me=scope.me if own else "-")
        self.inside += 1
        self.unused += 1
        if self.often(12):
            # It calls itself until `left` is 0.
            left = self.fresh("left")
            last = self.expr(t, body, 1)
            more = self.expr(t, body.plus(AGAIN, t).plus(left, between(0, 2)), depth)
            again = f"{name}({', '.join([f'{left} - 1'] + [n for n, _ in params])})"
            text = f"{last} if {left} <= 0 else {more.replace(AGAIN, again)}"
            params, args = [(left, between(0, 2))] + params, ["2"] + args
        else:
            text = self.expr(t, body, depth)
        self.inside -= 1
        self.unused -= 1
        head = f"({', '.join(f'{n}: {u.text}' for n, u in params)})" if params else ""
        (self.own_defs if own else self.shared_defs).append(f"def {name}{head} = {text}")
        known.append((name, params, t))
        return f"{name}({', '.join(args)})" if args else name

    def domain(self, t):
        if t.kind == "bool":
            return "{true, false}"
        return t.text

    def number(self, scope, d):
        if d > 0 and self.looks and self.channels and self.often(12):
            return self.how_many(scope, d - 1)
        have = self.reading(scope, numeric)
        if d <= 0 or self.often(25):
            return self.one(have) if have and self.often(75) else str(self.one([0, 1, 2, 3, -1]))
        r = self.r.random()
        a = lambda: self.number(scope, d - 1)
        if r < 0.35:
            return f"({a()} {self.one('+-')} {a()})"
        if r < 0.42:
            return f"({a()} * {self.one([2, 3, -1])})"
        if r < 0.48:
            return f"({a()} / {self.one([2, 3, -2])})"
        if r < 0.54:
            return f"({a()} mod {self.one([2, 3])})"
        if r < 0.6:
            return f"{self.one(['min', 'max'])}({a()}, {a()})"
        if r < 0.64:
            return f"abs({a()})"
        big = self.reading(scope, lambda t: t.kind in ("set", "list", "map"))
        if r < 0.72 and big:
            return f"len({self.one(big)})"
        if r < 0.76:
            found = self.picked(scope, numeric)
            if found:
                return found
        if r < 0.86:
            x, s, t = self.members(scope, d - 1)
            return f"(count {x} in {s}: {self.bool(scope.plus(x, t), d - 1)})"
        if r < 0.95:
            x, s, t = self.members(scope, d - 1)
            return f"(sum {x} in {s}: {self.number(scope.plus(x, t), d - 1)})"
        return f"({a()} if {self.bool(scope, d - 1)} else {a()})"

    def picked(self, scope, want):
        """An element of a list or set that is not empty."""
        some = []
        for name, t in scope.reads:
            if t.kind in ("list", "set") and want(t.of[0]):
                some += [(f"{f}({name})", name, t) for f in ("first", "last")]
                if t.kind == "set" and numeric(t.of[0]):
                    some += [(f"{f}({name})", name, t) for f in ("min", "max")]
                if t.kind == "list":
                    some += [(f"{name}[0]", name, t), (f"{name}[len({name}) - 1]", name, t)]
            if t.kind == "optional" and want(t.of[0]):
                return f"({name} if {name} != none else {self.literal(t.of[0])})"
        if not some:
            return None
        text, name, t = self.one(some)
        return f"({text} if len({name}) > 0 else {self.literal(t.of[0])})"

    def chosen(self, t, scope, d):
        """The first of some values that fits."""
        some = [n for n, u in scope.reads if u.kind in ("list", "set") and u.of[0] == t]
        if t.kind in ("range", "names", "ref", "bool"):
            some.append(self.domain(t))
        if not some:
            return None
        s, x = self.one(some), self.local("x", scope)
        fits = self.bool(scope.plus(x, t), d)
        if self.often(30):
            fits = f"{self.bool(scope.plus(x, t), 0)}: {fits}"
            choice, there = f"choose {x} in {s} where {fits}", f"some {x} in {s} where {fits}"
        else:
            choice, there = f"choose {x} in {s}: {fits}", f"some {x} in {s}: {fits}"
        # Sometimes nothing fits, but not where the value may go unused, since
        # TLC does not look at it there.
        if self.often(10) and not self.unused:
            return f"({choice})"
        return f"(({choice}) if ({there}) else {self.literal(t)})"

    def folded(self, t, scope, d):
        """A value that is worked out from one element after the other."""
        some = [(n, u.of[0]) for n, u in scope.reads if u.kind in ("list", "set")]
        few = self.one([BOOL, between(0, 2), self.small()])
        some.append((self.domain(few), few))
        (s, u), x = self.one(some), self.local("x", scope)
        first, r = self.expr(t, scope, d), self.local("r", scope.plus(x, u))
        inner = scope.plus(x, u).plus(r, t).plus(r, t)
        where = f" where {self.bool(inner, 0)}" if self.often(30) else ""
        # The start and the element may go unused.
        self.unused += 1
        step = self.expr(t, inner, d)
        self.unused -= 1
        return f"(fold {r} from {first} for {x} in {s}{where}: {step})"

    def members(self, scope, d):
        """A new name, a set or list to take it from, and its type."""
        x = self.local("x", scope)
        if self.outlines and self.inside < 3 and self.often(45):
            t = self.small()
            many = set_of(t) if self.often(60) else list_of(t, self.one([1, 2, 3]))
            return x, self.outline(many, scope, max(d, 1)), t
        have = [(n, t) for n, t in scope.reads if t.kind in ("set", "list")]
        if have and self.often(40):
            n, t = self.one(have)
            return x, n, t.of[0]
        maps = [(n, t) for n, t in scope.reads if t.kind == "map"]
        if maps and self.often(25):
            n, t = self.one(maps)
            return (x, f"keys({n})", t.of[0]) if self.often(50) else (x, f"values({n})", t.of[1])
        if self.often(5):
            return x, f"range({self.one([0, 1])}, {self.one([1, 2, 3])})", between(0, 2)
        if self.often(12):
            some = [self.r.randint(-3, 3) for _ in range(self.one([1, 2, 3]))]
            return x, f"[{', '.join(map(str, some))}]", between(min(some), max(some))
        t = self.small()
        if self.often(25):
            return x, f"({self.set(set_of(t), scope, d)})", t
        return x, self.domain(t), t

    def set(self, t, scope, d):
        of = t.of[0]
        have = self.reading(scope, lambda u: u == t)
        r = self.r.random()
        x = self.local("x", scope)
        if r < 0.25 and have:
            return f"{self.one(['with', 'without'])}({self.one(have)}, {self.expr(of, scope, d)})"
        if r < 0.45 and d > 0:
            a, b = self.set(t, scope, d - 1), self.set(t, scope, d - 1)
            return f"({a} {self.one('|&-')} {b})"
        if r < 0.65 and d > 0:
            body = self.bool(scope.plus(x, of), d - 1)
            return f"{{{x} for {x} in {self.domain(of)} if {body}}}"
        if r < 0.75 and d > 0:
            y, s, u = self.members(scope, d - 1)
            return f"{{{self.expr(of, scope.plus(y, u), d - 1)} for {y} in {s}}}"
        if r < 0.85:
            some = {self.expr(of, scope, d - 1) for _ in range(self.one([1, 2]))}
            return "{" + ", ".join(sorted(some)) + "}"
        return self.one(have) if have else self.literal(t)

    def list(self, t, scope, d):
        of, most = t.of
        have = self.reading(scope, lambda u: u == t)
        if have:
            l = self.one(have)
            item = self.expr(of, scope, d)
            r = self.r.random()
            if r < 0.5:
                return f"(append({l}, {item}) if len({l}) < {most} else {l})"
            if r < 0.7:
                return f"(rest({l}) if len({l}) > 0 else {l})"
            if r < 0.8:
                x = self.local("x", scope)
                keep = self.bool(scope.plus(x, of), d - 1)
                return f"[{x} for {x} in {l} if {keep}]"
        return "[" + ", ".join(self.expr(of, scope, d - 1) for _ in range(self.r.randint(0, most))) + "]"

    def bool(self, scope, d):
        """A condition, tried again when it compares a thing with itself."""
        if d > 0 and self.looks and self.channels and self.often(25):
            return self.about_messages(scope, d - 1)
        if d > 0 and self.asks and self.often(12):
            return self.can_happen(scope)
        for _ in range(4):
            text = self.condition(scope, d)
            sides = text.strip("()").split(" ")
            if len(sides) != 3 or sides[0] != sides[2] and not self.fixed(sides):
                break
        return text

    def fixed(self, sides):
        """Whether both sides are plain values."""
        plain = lambda s: s.lstrip("-").isdigit() or s in self.enum.of
        return plain(sides[0]) and plain(sides[2])

    def condition(self, scope, d):
        have = self.reading(scope, lambda t: t.kind == "bool")
        if d <= 0 and have and self.often(40):
            return self.one(have)
        r = self.r.random()
        if d > 0 and r < 0.35:
            a, b = self.bool(scope, d - 1), self.bool(scope, d - 1)
            return f"({a} {self.one(['and', 'or', 'and', 'or', 'implies'])} {b})"
        if d > 0 and r < 0.42:
            return f"(not {self.bool(scope, d - 1)})"
        if d > 0 and r < 0.55:
            x, s, t = self.members(scope, d - 1)
            return f"({self.one(['all', 'some'])} {x} in {s}: {self.bool(scope.plus(x, t), d - 1)})"
        if r < 0.62 and scope.me is None:
            at = self.places()
            if at:
                return self.one(at)
        if r < 0.75:
            op = self.one(["<", "<=", ">", ">=", "==", "!="])
            return f"({self.number(scope, d)} {op} {self.number(scope, max(d - 1, 0))})"
        if r < 0.8 and d > 0:
            t = self.small()
            return f"({self.expr(t, scope, d - 1)} {self.one(['in', 'not in'])} {self.set(set_of(t), scope, d - 1)})"
        lists = [(n, t) for n, t in scope.reads if t.kind == "list"]
        if lists and self.often(12):
            # The second half makes sense only after the first.
            n, t = self.one(lists)
            v, x = self.expr(t.of[0], scope, 0), self.local("x", scope)
            return self.one([
                f"(len({n}) == 0 or {n}[0] == {v})",
                f"({n} == [] or last({n}) != {v})",
                f"(len({n}) > 0 implies {n}[0] == {v})",
                f"(len({n}) > 0 and {n}[len({n}) - 1] == {v})",
                f"(some {x} in 0..1: {x} >= len({n}) or {n}[{x}] == {v})",
            ])
        sets = [(n, t) for n, t in scope.reads if t.kind == "set"]
        if r < 0.84 and sets:
            n, t = self.one(sets)
            if self.often(25):
                return f"({self.set(t, scope, d - 1)} in powerset({n}))"
            if self.often(80):
                return f"({n} subset of {self.set(t, scope, d - 1)})"
        vars = [(n, t) for n, t in scope.reads if t.kind != "bool"]
        if not vars:
            return self.one(["true", "false"])
        if self.often(4):
            of = self.enum.of
            one = lambda: f"({self.expr(self.enum, scope, 0)}, {self.expr(self.enum, scope, 0)})"
            edges = "{" + ", ".join(sorted({one(), one()})) + "}"
            if self.often(50):
                return f"reachable({edges}, {self.one(of)}, {self.expr(self.enum, scope, 0)})"
            return f"({one()} in closure({edges}))"
        n, t = self.one(vars)
        return f"({n} {self.one(['==', '!='])} {self.expr(t, scope, max(d - 1, 0))})"

    def places(self):
        """Conditions on where the processes are."""
        found = []
        for a in self.actors:
            copies = a["ref"].of if a["ref"] else [a["name"]]
            for c in copies:
                found += [f"({c} is at {s})" for s in a["steps"]]
                if a["steps"]:
                    found.append(f"({c} is done)")
        return found

    # Steps.

    def line(self, indent, text):
        self.out.append("    " * indent + text)

    def guard(self, i, scope):
        if self.often(45):
            self.line(i, f"when {self.bool(scope, 1)}")

    def block(self, i, scope, n, sends=True):
        """Some statements; gives back whether there are any."""
        self.unused += 1
        for _ in range(n):
            scope = self.statement(i, scope, sends)
        self.unused -= 1

    def statement(self, i, scope, sends):
        r = self.r.random()
        if r < 0.12:
            self.line(i, f"if {self.bool(scope, 1)}:")
            self.block(i + 1, scope, 1, sends)
            if self.often(30):
                self.line(i, f"elif {self.bool(scope, 1)}:")
                self.block(i + 1, scope, 1, sends)
            if self.often(60):
                self.line(i, "else:")
                self.block(i + 1, scope, 1, sends)
            return scope
        if r < 0.17:
            x, s, t = self.members(scope, 1)
            self.line(i, f"for {x} in {s}:")
            self.block(i + 1, scope.plus(x, t), 1, False)
            return scope
        if r < 0.24:
            t, x = self.type(), self.local("l", scope)
            if t.kind == "tuple":
                y = self.fresh("l")
                self.line(i, f"let ({x}, {y}) = {self.expr(t, scope, 1)}")
                return scope.plus(x, t.of[0]).plus(y, t.of[1])
            if t.kind in ("range", "names", "bool", "ref", "record"):
                self.line(i, f"let {x} = {self.expr(t, scope, 1)}")
                return scope.plus(x, t)
        if r < 0.31:
            t, x = self.small(), self.local("p", scope)
            s = self.domain(t) if self.often(60) else self.set(set_of(t), scope, 1)
            self.line(i, f"pick {x} from {s}")
            return scope.plus(x, t)
        if r < 0.37:
            unions = [(n, t) for n, t in scope.reads if t.kind == "union"]
            if unions:
                n, t = self.one(unions)
                self.line(i, f"match {n}:")
                self.cases(i + 1, t, scope, sends)
                return scope
        if r < 0.41 and self.pools:
            a = self.one(self.pools)
            of = ", ".join(f"{n}: {self.expr(t, scope, 1)}" for n, t in a["vars"])
            self.line(i, f"spawn {a['name']}({of})")
            return scope
        if r < 0.39:
            self.line(i, f'assert {self.bool(scope, 1)}, "checked"')
            return scope
        if r < 0.5 and sends and self.channels:
            self.send(i, scope)
            return scope
        self.assign(i, scope)
        return scope

    def cases(self, i, t, scope, sends):
        for name, fields in t.of:
            if self.often(20):
                break
            names = [(self.fresh("f"), u) for _, u in fields]
            inside = scope
            for x, u in names:
                inside = inside.plus(x, u)
            of = ", ".join(f"{f}: {x}" for (f, _), (x, _) in zip(fields, names))
            self.line(i, f"case {name}({of}):" if fields else f"case {name}:")
            self.block(i + 1, inside, 1, sends)
        self.line(i, "case _:")
        self.block(i + 1, scope, 1, sends)

    def partial(self, i, scope):
        """Changes a place that exists only on some condition."""
        found = []
        lists = [(n, t) for n, t in scope.reads if t.kind == "list"]
        for name, t in scope.writes:
            if t.kind == "optional" and t.of[0].kind == "record":
                f, u = self.one(t.of[0].of)
                found.append((f"{name} != none", f"{name}.{f}", u))
            if t.kind == "list":
                at = self.one([0, t.of[1] - 1])
                found.append((f"len({name}) > {at}", f"{name}[{at}]", t.of[0]))
            if t.kind == "map":
                found += [(f"len({n}) > 0", f"{name}[{n}[0]]", t.of[1]) for n, u in lists if u.of[0] == t.of[0]]
        for a in self.actors:
            for w, u in a["vars"] if a["ref"] else []:
                found += [(f"len({n}) > 0", f"{n}[0].{w}", u) for n, t in lists if t.of[0] == a["ref"]]
                found += [(f"{n} != none", f"{n}.{w}", u) for n, t in scope.writes
                          if t.kind == "optional" and t.of[0] == a["ref"]]
        # Through names and variables that hold a copy.
        for name, t in scope.reads:
            for a in self.actors:
                if a["ref"] and t == a["ref"]:
                    for w, u in a["vars"]:
                        found.append((None, f"{name}.{w}", u))
                        found += [(None, f"{name}.{w}.{v}", o) for v, o in a["vars"] if u == a["ref"]]
        if not found:
            return False
        test, place, t = self.one(found)
        # Sometimes the condition is forgotten.
        if test is None or test.endswith("!= none") and self.often(10):
            self.line(i, f"{place} = {self.expr(t, scope, 1)}")
            return True
        self.line(i, f"if {test}:")
        self.line(i + 1, f"{place} = {self.expr(t, scope, 1)}")
        if self.often(30):
            self.line(i, "else:")
            self.assign(i + 1, scope)
        return True

    def assign(self, i, scope):
        if self.often(20) and self.partial(i, scope):
            return
        name, t = self.one(scope.writes)
        if numeric(t) and self.often(35):
            up = t.kind == "int" or self.often(4)
            if up:
                for _ in range(self.one([1, 1, 2])):
                    self.line(i, f"{name} {self.one(['+=', '-='])} {self.one([1, 1, 3, 9])}")
            else:
                lo, hi = t.of
                step = self.one([f"min({name} + 1, {hi})", f"max({name} - 1, {lo})"])
                self.line(i, f"{name} = {step}")
        elif t.kind == "map" and self.often(70):
            k = self.expr(t.of[0], scope, 1)
            if t.of[1].kind == "map" and self.often(70):
                k += f"][{self.expr(t.of[1].of[0], scope, 1)}"
                t = t.of[1]
            self.line(i, f"{name}[{k}] = {self.expr(t.of[1], scope, 1)}")
        elif t.kind == "record" and self.often(60):
            f, u = self.one(t.of)
            self.line(i, f"{name}.{f} = {self.expr(u, scope, 1)}")
        else:
            value = next((v for v in (self.expr(t, scope, 2) for _ in range(5)) if v != name), name)
            self.line(i, f"{name} = {value}")

    def message(self, scope):
        name, fields = self.one(self.union.of)
        if not fields:
            return name
        return self.fields(name, fields, lambda u: self.expr(u, scope, 1), "()")

    def waiting(self, scope, d):
        """The messages in a channel."""
        c = self.one(self.channels)
        return c["name"] + (f"[{self.expr(c['per'], scope, d)}]" if c["per"] else "")

    def can_happen(self, scope):
        """Whether a step of the model is possible."""
        if self.events and (self.often(60) or not self.actors):
            event = self.one(self.events)
            if "[" in event and self.often(40):
                # Any copy, or some copy with a name.
                actor, step = event.split("[")[0], event.split("].")[-1]
                c = self.local("c", scope)
                return self.one([f"(enabled {actor}.{step})", f"(some {c} in {actor}: enabled {c}.{step})"])
            return f"(enabled {event})"
        if not self.actors:
            return "true"
        a = self.one(self.actors)
        who = self.one([a["name"], *(a["ref"].of if a["ref"] else [])])
        verb = self.one(["sends", "receives"])
        name, fields = self.one(self.union.of)
        parts = ", ".join(f"{f}: _" if self.often(60) else f"{f}: {self.expr(t, scope, 0)}" for f, t in fields)
        what = "_" if self.often(30) else f"{name}({parts})" if fields else name
        return f"(enabled ({who} {verb} {what}))"

    def about_messages(self, scope, d):
        """A condition on the messages in a channel, in any order."""
        c, m = self.waiting(scope, 0), self.local("m", scope)
        inner = scope.plus(m, self.union)
        r = self.r.random()
        if r < 0.3:
            return f"({self.message(scope)} {self.one(['in', 'not in'])} {c})"
        if r < 0.65:
            where = f" where {self.bool(inner, 0)}" if self.often(30) else ""
            return f"({self.one(['all', 'some'])} {m} in {c}{where}: {self.bool(inner, d)})"
        if r < 0.8:
            return f"({{{m} for {m} in {c}}} == {{{self.message(scope)}}})"
        return f"({self.how_many(scope, d)} {self.one(['<', '==', '>'])} {self.one([0, 1, 2])})"

    def how_many(self, scope, d):
        c, m = self.waiting(scope, 0), self.local("m", scope)
        inner = scope.plus(m, self.union)
        r = self.r.random()
        if r < 0.4:
            return f"len({c})"
        if r < 0.7:
            return f"(count {m} in {c}: {self.bool(inner, d)})"
        return f"(sum {m} in {c}: {self.number(inner, d)})"

    def send(self, i, scope):
        c = self.one(self.channels)
        if c["per"] and self.often(30):
            self.line(i, f"broadcast {self.message(scope)} on {c['name']}")
            return
        to = f"[{self.expr(c['per'], scope, 1)}]" if c["per"] else ""
        self.line(i, f"send {self.message(scope)} on {c['name']}{to}")

    def options(self, *extra):
        r = self.r.random()
        some = list(extra)
        if r < 0.2 or self.lazy:
            some.append("unfair")
        elif r < 0.35:
            some.append("strongly fair")
        return f" ({', '.join(some)})" if some else ""

    def progress(self):
        return ["progress"] if self.live and self.often(8) else []

    def action(self, i, scope, prefix=""):
        name = self.fresh("Act")
        param = ""
        if self.often(20):
            t, x = self.small(), self.local("q", scope)
            param = f"({x}: {t.text})"
            scope = scope.plus(x, t)
        good = self.progress()
        self.line(i, f"action {name}{param}{self.options(*good)}:")
        start = len(self.out)
        self.guard(i + 1, scope)
        self.block(i + 1, scope, self.one([1, 2, 2, 3]))
        self.events.append(prefix + name)
        self.actions.append((self.current, name))
        if good and self.often(40):
            # The same step again, but not marked.
            body = self.out[start:]
            self.line(i, f"action {self.fresh('Act')}{param}{self.options()}:")
            self.out += body

    def process(self, i, a, scope):
        self.line(i, f"process{self.options()}:")
        i += 1
        looping = self.often(65)
        if looping:
            self.line(i, "loop:")
            i += 1
        steps = self.one([1, 2, 2, 3])
        a["steps"].append("start")
        for k in range(steps):
            if k:
                name = self.fresh("s")
                self.line(i, f"then {name}{' (progress)' if self.progress() else ''}")
                a["steps"].append(name)
            inside = scope
            mine = [c for c in self.channels if c["per"] in (None, a["ref"])]
            if mine and self.often(35):
                c = self.one(mine)
                at = f"{c['name']}[me]" if c["per"] else c["name"]
                if self.often(50):
                    x = self.local("m", scope)
                    self.line(i, f"receive {x} from {at}")
                    inside = inside.plus(x, self.union)
                else:
                    text, inside = self.pattern(inside)
                    self.line(i, f"receive {text} from {at}")
            else:
                self.guard(i, scope)
            if self.often(15) and k:
                self.line(i, f"if {self.bool(inside, 1)}:")
                name = self.fresh("s")
                self.assign(i + 1, inside)
                self.line(i + 1, f"then {name}")
                a["steps"].append(name)
                self.assign(i + 1, scope)
            if self.often(10):
                x, over, t = self.members(inside, 1)
                self.line(i, f"for {x} in {over}:")
                self.block(i + 1, inside.plus(x, t), 1)
                name = self.fresh("s")
                self.line(i + 1, f"then {name}")
                a["steps"].append(name)
                self.block(i + 1, scope.plus(x, t), 1)
                continue
            self.block(i, inside if self.often(50) else scope, self.one([1, 1, 2]))
        if self.ends and self.often(75 if looping else 25):
            self.ending(i, a, scope, 2)
            return
        if self.often(20) or not looping and a["how"] == "pool" and self.often(50):
            self.line(i, "stop")

    def ending(self, i, a, scope, depth):
        """The end of a loop or branch, where a `then` may be the last to run."""

        def then(i):
            name = self.fresh("s")
            self.line(i, f"then {name}")
            a["steps"].append(name)

        def end(i, scope):
            if depth and self.often(35):
                self.ending(i, a, scope, depth - 1)
                return
            some = self.often(60)
            if some:
                self.block(i, scope, 1)
            if not some or self.often(80):
                then(i)

        if self.often(40):
            then(i)
            if self.often(50):
                self.block(i, scope, 1)
        r = self.r.random()
        if r < 0.45:
            x, over, t = self.members(scope, 1)
            self.line(i, f"for {x} in {over}:")
            end(i + 1, scope.plus(x, t))
        elif r < 0.8:
            have = [n for n, t in scope.reads if t == self.enum]
            if have:
                e = self.one(have)
            else:
                e = self.fresh("c")
                self.line(i, f"pick {e} from Colour")
            self.line(i, f"match {e}:")
            for name in self.r.sample(self.enum.of, self.one([1, 2, len(self.enum.of)])):
                self.line(i + 1, f"case {name}:")
                end(i + 2, scope)
        elif r < 0.95:
            self.line(i, f"if {self.bool(scope, 1)}:")
            end(i + 1, scope)
            if self.often(70):
                self.line(i, "else:")
                end(i + 1, scope)
        else:
            self.line(i, "loop:")
            end(i + 1, scope)

    def pattern(self, scope):
        name, fields = self.one(self.union.of)
        if not fields:
            return name, scope
        parts = []
        for f, t in fields:
            if self.often(20):
                parts.append(f"{f}: _")
                continue
            x = self.fresh("f")
            parts.append(f"{f}: {x}")
            scope = scope.plus(x, t)
        return f"{name}({', '.join(parts)})", scope

    def handler(self, i, a, scope):
        mine = [c for c in self.channels if c["per"] in (None, a["ref"])]
        if not mine:
            return
        c = self.one(mine)
        at = f"{c['name']}[me]" if c["per"] else c["name"]
        text, inside = self.pattern(scope)
        self.line(i, f"on {text} from {at}:")
        if self.often(20):
            self.line(i + 1, f"when {self.bool(inside, 1)}")
        self.block(i + 1, inside, self.one([1, 2]))

    def initial(self, t):
        if t.kind not in ("list", "int") and self.often(10):
            return "any"
        return self.literal(t)

    # The whole model.

    def build(self):
        r = self.r
        names = ["red", "green", "blue"][: self.one([2, 3])]
        self.enum = Ty("names", "Colour", *names)
        self.line(0, 'model "Random"')
        self.line(0, "type Colour = " + " | ".join(names))
        self.sweep = self.often(6)
        if self.sweep:
            self.line(0, "const K = 1")
        plan = []
        for _ in range(self.one([0, 1, 1, 2])):
            name = self.fresh("Actor")
            how = self.one(["one", "count", "count", "keyed", "one", "count", "count", "keyed", "pool"])
            a = {"name": name, "vars": [], "steps": [], "ref": None, "how": how}
            if how in ("count", "pool"):
                a["ref"] = Ty("ref", name, *[f"{name}[{i}]" for i in range(1, self.one([1, 2, 2]) + 1)])
            elif how == "keyed":
                a["ref"] = Ty("ref", name, *[f"{name}[{n}]" for n in names[:2]])
            plan.append(a)
            if how == "pool":
                self.pools.append(a)
        self.actors = plan
        fields = lambda: [(self.fresh("f"), self.small()) for _ in range(self.one([1, 2]))]
        self.record = Ty("record", "Box", *fields())
        self.line(0, "type Box = { " + ", ".join(f"{f}: {t.text}" for f, t in self.record.of) + " }")
        data = fields()
        variants = [("Ping", []), ("Data", data), ("Stop", [])][: self.one([2, 3])]
        if self.often(40):
            # The same names, often for something else.
            share = lambda f: f if self.often(70) else self.fresh("f")
            variants.append(("More", [(share(f), self.small()) for f, _ in data]))
        self.union = Ty("union", "Msg", *variants)
        show = lambda v: v[0] + (f"({', '.join(f'{f}: {t.text}' for f, t in v[1])})" if v[1] else "")
        self.line(0, "type Msg = " + " | ".join(show(v) for v in variants))
        for _ in range(self.one([2, 2, 3, 4])):
            t = self.type() if self.often(90) else INT
            name = self.fresh("v")
            if self.often(15):
                # TLC orders fields by where it first met their names.
                used = [n for n, _ in self.globals]
                shared = [f for f, _ in [*self.record.of, *data] if f not in used]
                name = self.one(shared + ["msg"] * ("msg" not in used) or [name])
            self.globals.append((name, t))
            self.line(0, f"var {name}: {t.text} = {self.initial(t)}")
        for a in self.actors:
            for _ in range(self.one([0, 1, 1])):
                a["vars"].append((self.fresh("w"), self.small() if self.often(80) else self.type()))
        for _ in range(self.one([0, 0, 1]) if self.actors else 0):
            per = self.one([None] + [a["ref"] for a in self.actors if a["ref"]])
            c = {"name": self.fresh("net"), "per": per}
            some = [o for o in ["reorder", "lossy", "duplicate", "drop when full"] if self.often(18)]
            if "lossy" in some and self.often(40):
                some[some.index("lossy")] = "unfair loss"
            text = f" ({', '.join(some)})" if some else ""
            to = f" per {per.text}" if per else ""
            self.line(0, f"channel {c['name']}{to}: Msg max {self.one([1, 1, 2])}{text}")
            self.channels.append(c)
        scope = Scope(self.globals, self.globals)
        # A variable that nothing else reads, so it may be ignored.
        self.noted = self.often(5)
        if self.noted:
            self.line(0, "var noted: 0..2 = 0")
            scope.writes.append(("noted", between(0, 2)))
        if self.sweep:
            scope = scope.plus("K", INT)
        for _ in range(self.one([0, 0, 1])):
            name, t = self.fresh("def"), self.one([BOOL, INT, self.small()])
            # Whoever calls it may not use the value.
            self.unused += 1
            self.line(0, f"def {name} = {self.expr(t, scope, 2)}")
            self.unused -= 1
            scope = Scope(scope.reads + [(name, t)], scope.writes)
        for _ in range(self.one([2, 3, 3, 4]) if not self.actors or self.often(60) else 0):
            self.action(0, scope)
        for a in self.actors:
            self.actor(a, scope)
        if self.often(8):
            self.line(0, f"assume {self.condition(scope, 1)}")
        self.looks = True
        if self.often(15):
            self.line(0, f"done when {self.bool(scope, 1)}")
        if self.live:
            self.line(0, f'expect "live": {self.temporal(scope)}')
            if self.often(15):
                self.monitor(scope)
        else:
            self.rules(scope)
        self.line(0, "check:")
        self.line(1, "max states 20000")
        self.line(1, "int in -4..4")
        if self.sweep:
            self.line(1, f"K in {self.one(['0..1', '{1, 3}'])}")
        if self.noted:
            self.line(1, "ignore noted")
        if self.often(40):
            self.line(1, "deadlock off")
        if not self.live and self.often(6):
            self.line(1, f"explore only where {self.bool(scope, 1)}")
        self.out += self.shared_defs
        if self.live and self.actions and self.often(40):
            self.fair()
        self.text = "\n".join(self.out) + "\n"

    def fair(self):
        """Lines that say of which actions a step has to happen."""
        for _ in range(self.one([1, 1, 2, 3])):
            strongly = "strongly " if self.often(35) else ""
            some = self.r.sample(self.actions, min(len(self.actions), self.one([1, 2, 2, 3])))
            a = some[0][0]
            each = a and a["ref"] and self.often(60)
            if each:
                some = [s for s in some if s[0] in (a, None)]
            names = []
            for b, name in some:
                at = next(i for i, l in enumerate(self.out) if re.match(rf" *action {name}\b", l))
                self.out[at] = re.sub(r" \((un|strongly )fair\)|, (un|strongly )fair", "", self.out[at])
                if b and b["ref"]:
                    one = "x" if each else self.one([b["name"], *b["ref"].of])
                    name = f"{one}.{name}"
                elif b:
                    name = f"{b['name']}.{name}"
                names.append(name)
            where = f" where x != {self.one(a['ref'].of)}" if each and self.often(20) else ""
            head = f" for each x in {a['name']}{where}" if each else ""
            self.line(0, f"{strongly}fair{head}: {' or '.join(names)}")

    def actor(self, a, scope):
        how = a["how"]
        copies = {
            "one": "",
            "count": f" count {len(a['ref'].of) if a['ref'] else 1}",
            "pool": f" pool {len(a['ref'].of) if a['ref'] else 1}",
            "keyed": " in {" + ", ".join(self.enum.of[:2]) + "}",
        }[how]
        faults = ""
        if self.often(12) and how != "pool":
            faults = " (may crash)"
            if self.often(70):
                back = [n for n, _ in a["vars"] if self.often(60)]
                faults = f" (may crash, restart resetting {', '.join(back)})" if back else faults
        self.line(0, f"actor {a['name']}{copies}{faults}:")
        top = len(self.out)
        self.current, self.own, self.own_defs = a, [], []
        for n, t in a["vars"]:
            self.line(1, f"var {n}: {t.text} = {self.initial(t)}")
        both = a["vars"] + scope.reads
        writes = a["vars"] * 2 + scope.writes
        me = a["ref"].text if a["ref"] else a["name"]
        mine = Scope(both, writes, me)
        if how in ("count", "pool"):
            mine = mine.plus("me.id", between(1, len(a["ref"].of)))
        elif how == "keyed":
            mine = mine.plus("me.id", self.enum)
        prefix = f"{self.one(a['ref'].of)}." if a["ref"] else f"{a['name']}."
        timer = self.often(12)
        if timer:
            self.line(1, "timer clock: 0..2")
        kinds = [k for k in ("process", "action", "handler") if self.often(50)] or ["action"]
        if how == "pool" and "process" not in kinds:
            kinds.append("process")
        if self.channels and "handler" not in kinds and self.often(50):
            kinds.append("handler")
        for k in kinds:
            if k == "process":
                self.process(1, a, mine)
                self.events += [prefix + s for s in a["steps"]]
            elif k == "action":
                self.action(1, mine, prefix)
            else:
                self.handler(1, a, mine)
        if timer:
            self.line(1, "action Wind:")
            self.line(2, f"when clock == none or clock expired")
            self.line(2, "start clock for 1")
            self.assign(2, mine)
        if kinds == ["handler"] and self.out[-1].startswith("actor"):
            self.action(1, mine, prefix)
        self.out[top:top] = ["    " + d for d in self.own_defs]
        self.current = None

    # Rules.

    def rules(self, scope):
        n = 0
        self.asks = True
        for _ in range(self.one([2, 3, 4])):
            n += 1
            r = self.r.random()
            if r < 0.4:
                rule = f"always {self.bool(scope, 2)}"
            elif r < 0.5:
                rule = f"never {self.bool(scope, 2)}"
            elif r < 0.7:
                rule = f"possible {self.bool(scope, 2)}"
            elif r < 0.8:
                rule = f"always {self.about_step(scope)}"
            elif r < 0.82:
                rule = self.bool(scope, 2)
            elif r < 0.86:
                rule = f"conserved {self.number(scope, 1)}"
            elif self.events:
                rule = f"never ({self.sequence(scope)})"
            else:
                rule = f"always {self.bool(scope, 1)}"
            self.line(0, f'expect "rule {n}": {rule}')
        if self.often(15) and self.events:
            self.line(0, f'scenario "a run": {self.sequence(scope)}')
        if self.often(12):
            self.monitor(scope)

    def about_step(self, scope):
        n, t = self.one(self.globals)
        r = self.r.random()
        if r < 0.4 and numeric(t):
            return f"({n} {self.one(['<=', '>=', '=='])} was {n})"
        if r < 0.7 and self.events:
            return f"(last step is {self.one(self.events)} implies {self.bool(scope, 1)})"
        return f"(was {n} == {self.literal(t)} implies {self.bool(scope, 1)})"

    def event(self, scope):
        if self.events and self.often(80):
            return self.one(self.events)
        return f"[{self.bool(scope, 1)}]"

    def sequence(self, scope):
        out = self.event(scope)
        for _ in range(self.one([1, 1, 2])):
            r = self.r.random()
            if r < 0.5:
                out += " then "
            elif r < 0.75:
                out += " then immediately "
            else:
                out += f" then, without {self.event(scope)}, "
            out += self.event(scope)
        return out

    def monitor(self, scope):
        self.asks = False
        self.line(0, 'monitor "watch":')
        self.line(1, "var seen: 0..2 = 0")
        inside = Scope([("seen", between(0, 2))] + scope.reads, [("seen", between(0, 2))])
        self.line(1, f"on {self.event(scope)}:")
        self.assign(2, inside)
        if self.often(60):
            self.line(1, f'assert {self.bool(inside, 1)}, "in order"')
        else:
            self.line(1, f"pending when {self.bool(inside, 1)}")

    def over_few(self, scope):
        """A condition, now and then for each of some numbers, or of none."""
        if self.often(80):
            return self.bool(scope, 1)
        x, last = self.local("x", scope), self.r.randint(0, 2)
        body = self.bool(scope.plus(x, between(1, 2)), 1)
        return f"({self.one(['all', 'some'])} {x} in 1..{last}: {body})"

    def temporal(self, scope):
        self.asks = True
        p = lambda: self.about_step(scope) if self.often(8) else self.over_few(scope)
        r = self.r.random()
        if r < 0.2:
            return f"eventually {p()}"
        if r < 0.4:
            return f"always eventually {p()}"
        if r < 0.55:
            return f"eventually always {p()}"
        if r < 0.8:
            return f"{p()} leads to {p()}"
        if r < 0.9:
            t, x = self.small(), self.local("x", scope)
            return f"for each {x} in {self.domain(t)}: always eventually {self.bool(scope.plus(x, t), 1)}"
        a, b = f"eventually {p()}", f"always {p()}"
        return f"({a}) {self.one(['and', 'or', 'implies'])} ({b})"


def model(seed):
    return Model(seed).text


class Pair:
    """A small model, and one that refines it from the file `name`, or almost."""

    def __init__(self, seed, name):
        self.r = random.Random(seed)
        r, one = self.r, self.r.choice
        self.actor, self.process = r.random() < 0.8, r.random() < 0.6
        self.shift = r.random() < 0.4
        fair = lambda: one(["", "", "", " (strongly fair)", " (unfair)"])
        actions = [(f"action {n}{fair()}:", self.body(False)) for n in "AB"[: one([1, 2])]]
        own = []
        if self.actor and self.process:
            body = self.body(True)
            for label in ["mid", "late"][: one([0, 1, 1, 2])]:
                body += [f"then {label}", *self.body(True)]
            if r.random() < 0.7:
                body = ["loop:", *("    " + l for l in body)]
            own.append((f"process{fair()}:", body))
        if self.actor and (not own or r.random() < 0.4):
            own.append((f"action Own{fair()}:", self.body(True)))
        rule = lambda: one(["always eventually {q}", "{p} leads to {q}", "eventually {q}"])
        cond = lambda: one(["t == 0", "t == 2", "b", "not b"] + ["o == none", "C[1].q == 1"] * self.actor)
        rules = [f'expect "live {i}": {rule().format(p=cond(), q=cond())}' for i in range(2)]
        self.text = "\n".join(['model "Simple"', *self.parts(actions, own, "t", str), *rules]) + "\n"

        self.change(one([*actions, *own])[1])
        lines = self.parts(actions, own, "tt" if self.shift else "t", self.meant if self.shift else str)
        if r.random() < 0.15:
            first = one([l for l in lines if re.search(r"= (0|1|false)$", l) and "var" in l])
            other = {"0": "1", "1": "2", "false": "true"}
            lines[lines.index(first)] = re.sub(r"\w+$", lambda m: other[m[0]], first)
        if r.random() < 0.4:
            lines += ["var more: 0..1 = 0", "action More:", "    more = 1 - more"]
        progress = " (progress)" if r.random() < 0.7 else ""
        where = [" where:", "    t means tt - 1"] if self.shift else [""]
        lines += ["done when true", f'refines "{name}"{progress}{where[0]}', *where[1:]]
        self.refined = "\n".join(['model "Detailed"', *lines]) + "\n"

    def body(self, own):
        """Some lines of a step, which change something."""
        r, one = self.r, self.r.choice
        whens = ["t == 0", "t < 2", "b", "not b", "t == 1 or b"]
        changes = ["t = (t + 1) mod 3", "t = 0", "t = 2", "b = not b", "b = t == 1"]
        if self.actor:
            whens += ["o == none"]
            changes += ["o = none"]
        if own:
            whens += ["o == me", "q == 0", "me.id == 1"]
            changes += ["o = me", "q = 1 - q", "q = 0"]
        out = [f"when {one(whens)}"] if r.random() < 0.7 else []
        if r.random() < 0.3:
            out += ["pick k from 0..1", "t = k"]
        out.append(one(changes))
        if r.random() < 0.4:
            out += [f"if {one(whens)}:", f"    {one(changes)}"]
            if r.random() < 0.5:
                out += ["else:", f"    {one(changes)}"]
        return out

    def change(self, body):
        """Leaves out a line, or adds one, so that the steps may not fit."""
        r = self.r.random()
        plain = [i for i, l in enumerate(body) if "=" in l and not l.lstrip().startswith("if")]
        i = self.r.choice(plain)
        if r < 0.3 and len(plain) > 1 and not body[i - 1].endswith(":"):
            del body[i]
        elif r < 0.5:
            body.insert(0, self.r.choice(["when b", "when t != 1"]))
        elif r < 0.6:
            indent = body[i][: len(body[i]) - len(body[i].lstrip())]
            body[i] = indent + "b = not b"

    def meant(self, line):
        """`line` with `tt`, which is one more than `t`."""
        found = re.fullmatch(r"( *)t = (.*)", line)
        value = lambda text: re.sub(r"\bt\b", "(tt - 1)", text)
        return f"{found[1]}tt = {value(found[2])} + 1" if found else value(line)

    def parts(self, actions, own, t, say):
        lines = [f"var {t}: " + ("1..3 = 1" if t == "tt" else "0..2 = 0"), "var b: bool = false"]
        if self.actor:
            lines += ["var o: C or none = none", "actor C count 2:", "    var q: 0..1 = 0"]
            lines += [f"    {l}" for head, body in own for l in [head, *("    " + say(l) for l in body)]]
        return lines + [l for head, body in actions for l in [head, *("    " + say(l) for l in body)]]


if __name__ == "__main__":
    import sys

    print(model(int(sys.argv[1])), end="")
