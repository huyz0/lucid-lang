import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.File;
import java.io.IOException;
import java.io.StringWriter;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import javax.tools.ToolProvider;

/**
 * Prints one Java or Kotlin method, and the methods it calls, in the format described in
 * design/flow-format.md.
 *
 * <pre>java Lower Bank.kt Bank transfer</pre>
 *
 * It reads class files from LUCID_JVM_CLASSPATH, or from the build directories of Gradle and
 * Maven. Java sources without class files are compiled to a temporary directory.
 */
public final class Lower {
    /** The translator cannot continue. */
    static final class Problem extends RuntimeException {
        Problem(String why) {
            super(why, null, false, false);
        }
    }

    public static void main(String[] args) throws IOException {
        if (args.length != 3) {
            System.err.println("usage: Lower <file.java|file.kt> <type> <method>");
            System.exit(2);
        }
        try {
            System.out.println(json(new Lower(Path.of(args[0]).toRealPath()).program(args[1], args[2])));
        } catch (Problem e) {
            System.err.println(e.getMessage());
            System.exit(1);
        }
    }

    // ---- Class files ----

    static final int STATIC = 8, FINAL = 16, SYNCHRONIZED = 32, BRIDGE = 64, SYNTHETIC = 0x1000;
    static final int INTERFACE = 0x200, ABSTRACT = 0x400, PRIVATE = 2;

    record Member(ClassFile owner, int flags, String name, String descriptor, Code code) {
        boolean is(int flag) {
            return (flags & flag) != 0;
        }

        String id() {
            return owner.name.replace('/', '.') + "." + name + descriptor;
        }
    }

    record Handler(int from, int to, int target, String type) {}

    record Code(byte[] bytes, List<Handler> handlers, TreeMap<Integer, Integer> lines, Map<Integer, String> names) {}

    /** The parts of a class file that the translation needs. */
    static final class ClassFile {
        final Object[] pool;
        /** Interfaces that lambdas in this class implement. */
        final Set<String> lambdas = new TreeSet<>();
        final int flags;
        final String name;
        final String parent;
        final List<String> interfaces = new ArrayList<>();
        final List<Member> fields;
        final List<Member> methods;
        String source;

        ClassFile(byte[] bytes) throws IOException {
            var in = new DataInputStream(new ByteArrayInputStream(bytes));
            if (in.readInt() != 0xCAFEBABE) {
                throw new Problem("not a class file");
            }
            in.readInt();
            pool = new Object[in.readUnsignedShort()];
            var dynamic = new ArrayList<Integer>();
            for (int i = 1; i < pool.length; i++) {
                int tag = in.readUnsignedByte();
                pool[i] = switch (tag) {
                    case 1 -> in.readUTF();
                    case 3 -> in.readInt();
                    case 4 -> in.readFloat();
                    case 5 -> in.readLong();
                    case 6 -> in.readDouble();
                    case 7, 8, 16, 19, 20 -> new int[] {in.readUnsignedShort()};
                    case 15 -> new int[] {in.readUnsignedByte(), in.readUnsignedShort()};
                    default -> new int[] {in.readUnsignedShort(), in.readUnsignedShort()};
                };
                if (tag == 8) {
                    // Tell a string constant from a class.
                    pool[i] = "";
                }
                if (tag == 5 || tag == 6) {
                    i++;
                }
                if (tag == 18) {
                    dynamic.add(i);
                }
            }
            for (int i : dynamic) {
                lambdas.add(returned((String) pool[((int[]) pool[((int[]) pool[i])[1]])[1]]));
            }
            flags = in.readUnsignedShort();
            name = type(in.readUnsignedShort());
            int above = in.readUnsignedShort();
            parent = above == 0 ? null : type(above);
            for (int n = in.readUnsignedShort(); n > 0; n--) {
                interfaces.add(type(in.readUnsignedShort()));
            }
            fields = members(in);
            methods = members(in);
            attributes(in, (attribute, data) -> {
                if (attribute.equals("SourceFile")) {
                    source = (String) pool[data.readUnsignedShort()];
                }
            });
        }

        String type(int index) {
            return (String) pool[((int[]) pool[index])[0]];
        }

        /** The owner, name and descriptor of a field or method. */
        String[] reference(int index) {
            int[] ref = (int[]) pool[index];
            int[] pair = (int[]) pool[ref[1]];
            return new String[] {type(ref[0]), (String) pool[pair[0]], (String) pool[pair[1]]};
        }

        interface Reader {
            void read(String name, DataInputStream data) throws IOException;
        }

        void attributes(DataInputStream in, Reader reader) throws IOException {
            for (int n = in.readUnsignedShort(); n > 0; n--) {
                String name = (String) pool[in.readUnsignedShort()];
                byte[] data = in.readNBytes(in.readInt());
                reader.read(name, new DataInputStream(new ByteArrayInputStream(data)));
            }
        }

        List<Member> members(DataInputStream in) throws IOException {
            var members = new ArrayList<Member>();
            for (int n = in.readUnsignedShort(); n > 0; n--) {
                int flags = in.readUnsignedShort();
                String name = (String) pool[in.readUnsignedShort()];
                String descriptor = (String) pool[in.readUnsignedShort()];
                var code = new Code[1];
                attributes(in, (attribute, data) -> {
                    if (attribute.equals("Code")) {
                        code[0] = code(data);
                    }
                });
                members.add(new Member(this, flags, name, descriptor, code[0]));
            }
            return members;
        }

        Code code(DataInputStream in) throws IOException {
            in.readInt();
            byte[] bytes = in.readNBytes(in.readInt());
            var handlers = new ArrayList<Handler>();
            for (int n = in.readUnsignedShort(); n > 0; n--) {
                int from = in.readUnsignedShort(), to = in.readUnsignedShort(), target = in.readUnsignedShort();
                int type = in.readUnsignedShort();
                handlers.add(new Handler(from, to, target, type == 0 ? null : type(type)));
            }
            var lines = new TreeMap<Integer, Integer>();
            var names = new HashMap<Integer, String>();
            attributes(in, (attribute, data) -> {
                if (attribute.equals("LineNumberTable")) {
                    for (int n = data.readUnsignedShort(); n > 0; n--) {
                        lines.put(data.readUnsignedShort(), data.readUnsignedShort());
                    }
                } else if (attribute.equals("LocalVariableTable")) {
                    for (int n = data.readUnsignedShort(); n > 0; n--) {
                        int start = data.readUnsignedShort();
                        data.readUnsignedShort();
                        String name = (String) pool[data.readUnsignedShort()];
                        data.readUnsignedShort();
                        int slot = data.readUnsignedShort();
                        if (start == 0) {
                            names.put(slot, name);
                        }
                    }
                }
            });
            return new Code(bytes, handlers, lines, names);
        }
    }

    // ---- The project ----

    final Path source;
    final String pkg;
    /** The directory that contains the packages. */
    final Path root;
    final Map<String, ClassFile> classes = new TreeMap<>();
    /** Superclasses of the type to prove, itself first. */
    final List<ClassFile> hierarchy = new ArrayList<>();
    final Map<String, Object> functions = new LinkedHashMap<>();
    final Deque<Member> todo = new ArrayDeque<>();
    /** Class files the user chose. They may be older than the source. */
    final String given = System.getenv("LUCID_JVM_CLASSPATH");
    boolean older;

    Lower(Path source) throws IOException {
        this.source = source;
        var text = Files.readString(source).replaceAll("(?s)/\\*.*?\\*/|//[^\n]*", " ");
        var found = Pattern.compile("(?m)^\\s*(?:@file:\\S+\\s+)*package\\s+([\\w.]+)").matcher(text);
        pkg = found.find() ? found.group(1).replace('.', '/') : "";
        var top = source.getParent();
        // Kotlin allows directories that do not follow the package.
        if (!pkg.isEmpty() && top.endsWith(pkg)) {
            top = top.resolve("../".repeat(pkg.split("/").length)).normalize();
        }
        root = top;
        load();
    }

    void load() throws IOException {
        var path = new LinkedHashSet<Path>();
        if (given != null && !given.isEmpty()) {
            for (var part : given.split(File.pathSeparator)) {
                path.add(Path.of(part));
            }
        } else {
            for (var dir = root; dir != null && path.isEmpty(); dir = dir.getParent()) {
                built(dir, path);
            }
        }
        boolean java = source.toString().endsWith(".java");
        if (java && (given == null || given.isEmpty())) {
            var out = Files.createTempDirectory("lucid-classes");
            try {
                compile(out, path);
                read(out);
            } finally {
                try (var files = Files.walk(out)) {
                    files.sorted((a, b) -> b.compareTo(a)).forEach(f -> f.toFile().delete());
                }
            }
        }
        for (var dir : path) {
            if (Files.isDirectory(dir)) {
                read(dir);
            }
        }
    }

    static void built(Path dir, Set<Path> path) throws IOException {
        for (var name : List.of("target/classes", "target/test-classes")) {
            if (Files.isDirectory(dir.resolve(name))) {
                path.add(dir.resolve(name));
            }
        }
        // build/classes/<language>/<source set>
        var classes = dir.resolve("build/classes");
        if (Files.isDirectory(classes)) {
            try (var found = Files.walk(classes, 2)) {
                found.filter(p -> p.getNameCount() == classes.getNameCount() + 2)
                        .filter(Files::isDirectory)
                        .sorted()
                        .forEach(path::add);
            }
        }
    }

    void compile(Path out, Set<Path> path) {
        var compiler = ToolProvider.getSystemJavaCompiler();
        if (compiler == null) {
            throw new Problem("a JDK is needed to compile " + source.getFileName());
        }
        var errors = new StringWriter();
        var options = List.of(
                "-d", out.toString(),
                "-g",
                "-proc:none",
                "-nowarn",
                "-implicit:class",
                "-sourcepath", root.toString(),
                "-classpath", String.join(File.pathSeparator, path.stream().map(Path::toString).toList()));
        var files = compiler.getStandardFileManager(null, null, null).getJavaFileObjects(source);
        if (!compiler.getTask(errors, null, null, options, null, files).call()) {
            throw new Problem("cannot compile " + source.getFileName()
                    + ". Set LUCID_JVM_CLASSPATH to its classes and libraries.\n" + errors);
        }
    }

    void read(Path dir) throws IOException {
        List<Path> files;
        try (var walk = Files.walk(dir)) {
            files = walk.filter(f -> f.toString().endsWith(".class")).sorted().toList();
        }
        for (var file : files) {
            var c = new ClassFile(Files.readAllBytes(file));
            boolean stale = c.name.startsWith(pkg)
                    && source.getFileName().toString().equals(c.source)
                    && Files.getLastModifiedTime(file).compareTo(Files.getLastModifiedTime(source)) < 0;
            if (stale && !classes.containsKey(c.name)) {
                if (given == null || given.isEmpty()) {
                    throw new Problem(source.getFileName() + " is newer than " + file
                            + ". Build the project first. If the build has nothing to do, set LUCID_JVM_CLASSPATH to "
                            + dir + " to use these classes.");
                }
                older = true;
            }
            classes.putIfAbsent(c.name, c);
        }
    }

    Map<String, Object> program(String type, String method) {
        var prefix = pkg.isEmpty() ? "" : pkg + "/";
        var types = classes.values().stream()
                .filter(c -> c.name.equals(prefix + type)
                        || c.name.startsWith(prefix) && c.name.indexOf('/', prefix.length()) < 0
                                && c.name.endsWith("$" + type))
                .toList();
        if (types.isEmpty()) {
            throw new Problem("no class " + (prefix + type).replace('/', '.')
                    + " was found. Build the project first, or set LUCID_JVM_CLASSPATH.");
        }
        if (types.size() > 1) {
            throw new Problem("several classes are named " + type);
        }
        for (var c = types.get(0); c != null; c = classes.get(c.parent)) {
            hierarchy.add(c);
        }
        Member entry = null;
        for (var c : hierarchy) {
            var named = c.methods.stream()
                    .filter(m -> !m.is(STATIC | BRIDGE | SYNTHETIC))
                    // Kotlin adds the module to the names of internal methods.
                    .filter(m -> m.name.equals(method) || m.name.startsWith(method + "$"))
                    .toList();
            if (named.size() > 1) {
                throw new Problem(type + "." + method + " has several overloads");
            }
            if (!named.isEmpty()) {
                entry = named.get(0);
                break;
            }
        }
        if (entry == null) {
            throw new Problem(type + " has no method " + method);
        }
        if (entry.code == null) {
            throw new Problem(type + "." + method + " is abstract");
        }
        todo.add(entry);
        while (!todo.isEmpty()) {
            var next = todo.remove();
            if (!functions.containsKey(next.id())) {
                functions.put(next.id(), new Body(next).function());
            }
        }
        var program = new LinkedHashMap<String, Object>();
        program.put("lucid_flow", 1);
        program.put("entry", entry.id());
        // A superclass outside the project may have more fields.
        if (hierarchy.get(hierarchy.size() - 1).parent.equals("java/lang/Object")) {
            program.put("fields", hierarchy.stream()
                    .flatMap(c -> c.fields.stream())
                    .filter(f -> !f.is(STATIC))
                    .map(Member::name)
                    .distinct()
                    .toList());
        }
        program.put("functions", functions);
        return program;
    }

    boolean isSubclass(ClassFile c, String of) {
        return c != null && (c.name.equals(of) || isSubclass(classes.get(c.parent), of)
                || c.interfaces.stream().anyMatch(i -> i.equals(of) || isSubclass(classes.get(i), of)));
    }

    /** The method a class runs for a call, or null if it is declared outside the project. */
    Member lookup(ClassFile c, String name, String descriptor) {
        for (var k = c; k != null; k = classes.get(k.parent)) {
            for (var m : k.methods) {
                if (m.name.equals(name) && m.descriptor.equals(descriptor)) {
                    return m;
                }
            }
        }
        // Default methods of interfaces.
        for (var k = c; k != null; k = classes.get(k.parent)) {
            for (var i : k.interfaces) {
                var m = lookup(classes.get(i), name, descriptor);
                if (m != null) {
                    return m;
                }
            }
        }
        return null;
    }

    /** Fields of other classes, and hidden ones, get a longer name. */
    String field(String owner, String name) {
        var declares = classes.get(owner);
        while (declares != null && declares.fields.stream().noneMatch(f -> f.name.equals(name) && !f.is(STATIC))) {
            declares = classes.get(declares.parent);
        }
        var first = hierarchy.stream()
                .filter(c -> c.fields.stream().anyMatch(f -> f.name.equals(name) && !f.is(STATIC)))
                .findFirst();
        return first.isPresent() && first.get() == declares ? name : owner + "::" + name;
    }

    Member declared(String owner, String name) {
        for (var c = classes.get(owner); c != null; c = classes.get(c.parent)) {
            for (var f : c.fields) {
                if (f.name.equals(name)) {
                    return f;
                }
            }
        }
        return null;
    }

    static String flowType(String descriptor) {
        return switch (descriptor.charAt(0)) {
            case 'Z' -> "bool";
            case 'B' -> "i8";
            case 'S' -> "i16";
            case 'C' -> "u16";
            case 'I' -> "i32";
            case 'J' -> "i64";
            default -> "ref";
        };
    }

    /** How the stack stores a value: I, J, F, D or A. */
    static char kind(String descriptor) {
        char c = descriptor.charAt(0);
        return "ZBSCI".indexOf(c) >= 0 ? 'I' : "JFD".indexOf(c) >= 0 ? c : 'A';
    }

    static List<String> parameters(String descriptor) {
        var found = Pattern.compile("\\[*(?:L[^;]+;|[A-Z])").matcher(descriptor.substring(1, descriptor.indexOf(')')));
        var types = new ArrayList<String>();
        while (found.find()) {
            types.add(found.group());
        }
        return types;
    }

    static String returned(String descriptor) {
        return descriptor.substring(descriptor.indexOf(')') + 1);
    }

    /** Library methods that do not call back into the project or throw in normal use. */
    static boolean quiet(String owner, String name) {
        boolean plain = owner.matches("java/lang/(String|StringBuilder|StringBuffer|Integer|Long|Short|Byte|Character"
                + "|Boolean|Double|Float|Math|Object|System|Enum)")
                || owner.matches("java/io/PrintStream|java/util/logging/.*|org/slf4j/.*|java/util/Objects")
                || owner.matches("java/time/.*|kotlin/io/ConsoleKt|kotlin/jvm/internal/Intrinsics")
                || owner.matches("kotlin/jvm/internal/InlineMarker|kotlin/text/StringsKt\\w*")
                || owner.matches("(java|kotlin)/.*(Exception|Error|Throwable)");
        boolean created = owner.startsWith("java/util/") && (name.equals("<init>") || name.equals("of"));
        return created || plain && !List.of("exit", "wait", "arraycopy", "load", "loadLibrary", "initCause").contains(name);
    }

    static boolean isLock(String type) {
        return type.matches("java/util/concurrent/locks/(Reentrant)?Lock");
    }

    static Map<String, Object> op(String name, Object... pairs) {
        var op = new LinkedHashMap<String, Object>();
        op.put("op", name);
        for (int i = 0; i < pairs.length; i += 2) {
            op.put((String) pairs[i], pairs[i + 1]);
        }
        return op;
    }

    static Map<String, Object> integer(long n) {
        return Map.of("int", Long.toString(n));
    }

    static final Map<String, Object> NULL = Map.of("null", true);

    // ---- One method ----

    /**
     * Kinds of the values on the stack and in the local variables. E is the exception a handler
     * received.
     */
    record Shape(String stack, String locals) {
        static String merge(String a, String b) {
            var out = new StringBuilder();
            for (int i = 0; i < Math.min(a.length(), b.length()); i++) {
                char x = a.charAt(i), y = b.charAt(i);
                out.append(x == y ? x : (x == 'E' || x == 'A') && (y == 'E' || y == 'A') ? 'A' : '-');
            }
            return out.toString();
        }

        Shape merge(Shape other) {
            return other == null ? this : new Shape(merge(stack, other.stack), merge(locals, other.locals));
        }
    }

    final class Body {
        final Member method;
        final Code code;
        final byte[] b;
        /** Flow blocks by the offset where they start. */
        final TreeMap<Integer, Integer> index = new TreeMap<>();
        final Map<Integer, Shape> shapes = new HashMap<>();
        final Map<Integer, List<Object>> blocks = new HashMap<>();
        /** Blocks that belong to no offset. They follow the others. */
        final List<List<Object>> extra = new ArrayList<>();
        final Map<Object, Integer> shared = new HashMap<>();
        List<Object> ops;
        StringBuilder stack;
        StringBuilder locals;
        int at;
        Deque<Integer> work = new ArrayDeque<>();
        boolean ended;

        Body(Member method) {
            this.method = method;
            this.code = method.code;
            this.b = code == null ? new byte[0] : code.bytes;
        }

        Map<String, Object> function() {
            var types = new ArrayList<String>();
            if (!method.is(STATIC)) {
                types.add("L" + method.owner.name + ";");
            }
            types.addAll(parameters(method.descriptor));
            var params = new ArrayList<Object>();
            List<Object> start = new ArrayList<>();
            var shape = new StringBuilder();
            int line = code == null || code.lines.isEmpty() ? 1 : code.lines.firstEntry().getValue();
            for (var type : types) {
                int slot = shape.length();
                var name = code == null ? null : code.names.get(slot);
                name = name == null ? "arg" + slot : name;
                params.add(Map.of("name", name, "type", flowType(type)));
                start.add(op("let", "to", local(slot), "value", name));
                char kind = kind(type);
                shape.append(kind);
                if (kind == 'J' || kind == 'D') {
                    shape.append('-');
                }
            }
            if (code == null) {
                start.add(op("unsupported", "why", method.id() + " has no bytecode"));
            } else {
                leaders();
                if (older) {
                    var why = "the class files match " + source.getFileName() + ", which is newer";
                    start.add(op("assume", "why", why));
                }
                if (method.is(SYNCHRONIZED)) {
                    start.add(op("lock", "of", monitor(start)));
                }
                start.add(op("jump", "to-block", index.get(0)));
                flow(0, new Shape("", shape.toString()));
                while (!work.isEmpty()) {
                    int next = work.remove();
                    block(next, shapes.get(next));
                }
            }
            var all = new ArrayList<Object>();
            all.add(start);
            for (int offset : index.keySet()) {
                // Nothing jumps to a block that was never reached.
                all.add(blocks.getOrDefault(offset, List.of(op("unsupported", "why", "unreachable"))));
            }
            all.addAll(extra);
            var f = new LinkedHashMap<String, Object>();
            f.put("name", method.name);
            f.put("file", file());
            f.put("line", line);
            f.put("result", returned(method.descriptor).equals("Z") ? "bool" : "other");
            f.put("params", params);
            f.put("blocks", all);
            return f;
        }

        String file() {
            var name = method.owner.source;
            if (name == null) {
                return method.owner.name;
            }
            int slash = method.owner.name.lastIndexOf('/');
            var folder = slash < 0 ? "" : method.owner.name.substring(0, slash);
            if (folder.equals(pkg) && name.equals(source.getFileName().toString())) {
                return source.toString();
            }
            var path = root.resolve(folder).resolve(name);
            return Files.exists(path) ? path.toString() : name;
        }

        Object monitor(List<Object> ops) {
            if (method.is(STATIC)) {
                ops.add(op("object", "to", "%monitor"));
                return "%monitor";
            }
            return code.names.getOrDefault(0, "arg0");
        }

        int u1(int i) {
            return b[i] & 255;
        }

        int u2(int i) {
            return u1(i) << 8 | u1(i + 1);
        }

        int s2(int i) {
            return (short) u2(i);
        }

        int s4(int i) {
            return u2(i) << 16 | u2(i + 2);
        }

        int length(int i) {
            int code = u1(i);
            if (code == 170) {
                int p = i + 4 & ~3;
                return p + 12 + 4 * (s4(p + 8) - s4(p + 4) + 1) - i;
            }
            if (code == 171) {
                int p = i + 4 & ~3;
                return p + 8 + 8 * s4(p + 4) - i;
            }
            if (code == 196) {
                return u1(i + 1) == 132 ? 6 : 4;
            }
            if (code == 16 || code == 18 || code >= 21 && code <= 25 || code >= 54 && code <= 58 || code == 169
                    || code == 188) {
                return 2;
            }
            if (code == 17 || code == 19 || code == 20 || code == 132 || code >= 153 && code <= 168
                    || code >= 178 && code <= 184 || code == 187 || code == 189 || code == 192 || code == 193
                    || code == 198 || code == 199) {
                return 3;
            }
            return code == 197 ? 4 : code == 185 || code == 186 || code == 200 || code == 201 ? 5 : 1;
        }

        /** Offsets and keys of a switch. The default comes last, without a key. */
        List<Integer> targets(int i, List<Integer> keys) {
            var targets = new ArrayList<Integer>();
            int p = i + 4 & ~3;
            if (u1(i) == 170) {
                for (int k = 0; k <= s4(p + 8) - s4(p + 4); k++) {
                    keys.add(s4(p + 4) + k);
                    targets.add(i + s4(p + 12 + 4 * k));
                }
            } else {
                for (int k = 0; k < s4(p + 4); k++) {
                    keys.add(s4(p + 8 + 8 * k));
                    targets.add(i + s4(p + 12 + 8 * k));
                }
            }
            targets.add(i + s4(p));
            return targets;
        }

        void leaders() {
            var starts = new TreeSet<Integer>(List.of(0));
            for (int i = 0; i < b.length; i += length(i)) {
                int code = u1(i);
                if (code >= 153 && code <= 167 || code == 198 || code == 199) {
                    starts.add(i + s2(i + 1));
                    starts.add(i + 3);
                } else if (code == 170 || code == 171) {
                    starts.addAll(targets(i, new ArrayList<>()));
                } else if (code == 200) {
                    starts.add(i + s4(i + 1));
                }
            }
            for (var h : code.handlers) {
                starts.add(h.target);
            }
            for (int start : starts) {
                if (start < b.length) {
                    index.put(start, index.size() + 1);
                }
            }
        }

        /** Record how a block is entered, and translate it again if that is new. */
        void flow(int offset, Shape shape) {
            var merged = shape.merge(shapes.get(offset));
            if (!merged.equals(shapes.put(offset, merged))) {
                work.add(offset);
            }
        }

        int go(int offset) {
            flow(offset, new Shape(stack.toString(), locals.toString()));
            return index.get(offset);
        }

        int block(List<Object> ops) {
            return shared.computeIfAbsent(ops, o -> fresh(ops));
        }

        String local(int slot) {
            return "%l" + slot;
        }

        String push(char kind) {
            stack.append(kind);
            return "%s" + (stack.length() - 1);
        }

        void push(char kind, Object value) {
            emit(op("let", "to", push(kind), "value", value));
        }

        String pop() {
            stack.setLength(stack.length() - 1);
            return "%s" + stack.length();
        }

        char top() {
            return stack.charAt(stack.length() - 1);
        }

        void emit(Map<String, Object> op) {
            var line = code.lines.floorEntry(at);
            if (line != null) {
                op.put("line", line.getValue());
            }
            if (List.of("get", "put", "at", "call", "fail").contains(op.get("op"))) {
                Integer handler = handler();
                if (handler != null) {
                    op.put("catch", handler);
                }
            }
            ops.add(op);
        }

        /** The block that runs if this instruction throws. */
        Integer handler() {
            for (var h : code.handlers) {
                if (h.from <= at && at < h.to) {
                    if (h.type == null || h.type.equals("java/lang/Throwable")) {
                        flow(h.target, new Shape("E", locals.toString()));
                        return index.get(h.target);
                    }
                    return block(List.of(op("unsupported", "why", "catches " + h.type.replace('/', '.'))));
                }
            }
            if (!method.is(SYNCHRONIZED)) {
                return null;
            }
            var release = new ArrayList<Object>();
            release.add(op("unlock", "of", monitor(release)));
            release.add(op("fail"));
            return block(release);
        }

        void unsupported(String why) {
            emit(op("unsupported", "why", why));
            ended = true;
        }

        void block(int start, Shape shape) {
            ops = new ArrayList<>();
            stack = new StringBuilder(shape.stack);
            locals = new StringBuilder(shape.locals);
            blocks.put(start, ops);
            ended = false;
            for (at = start; !ended; at += length(at)) {
                if (at != start && index.containsKey(at)) {
                    emit(op("jump", "to-block", go(at)));
                    break;
                }
                instruction(u1(at));
            }
        }

        void load(int slot) {
            push(locals.charAt(slot), local(slot));
        }

        void store(int slot) {
            char kind = top();
            boolean wide = kind == 'J' || kind == 'D';
            while (locals.length() < slot + (wide ? 2 : 1)) {
                locals.append('-');
            }
            locals.setCharAt(slot, kind);
            if (wide) {
                locals.setCharAt(slot + 1, '-');
            }
            emit(op("let", "to", local(slot), "value", pop()));
        }

        void unknown(char kind) {
            var type = kind == 'I' ? "i32" : kind == 'J' ? "i64" : "ref";
            emit(op("unknown", "to", push(kind), "type", type));
        }

        void object() {
            emit(op("object", "to", push('A')));
        }

        void math(String name, char kind) {
            var right = pop();
            var left = pop();
            var type = kind == 'I' ? "i32" : "i64";
            emit(op(name, "to", push(kind), "type", type, "args", List.of(left, right)));
        }

        void cast(String type, char kind) {
            var value = pop();
            emit(op("cast", "to", push(kind), "type", type, "value", value));
        }

        void branch(String test, Object left, Object right) {
            emit(op(test, "to", "%test", "args", List.of(left, right)));
            int then = go(at + s2(at + 1));
            emit(op("branch", "if", "%test", "then", then, "else", go(at + 3)));
            ended = true;
        }

        /** Move the top entries: `take` of them are copied below `skip` more. */
        void dup(int take, int skip) {
            int size = stack.length();
            var kinds = stack.substring(size - take - skip);
            var moved = kinds.substring(skip) + kinds;
            int base = size - take - skip;
            for (int i = 0; i < kinds.length(); i++) {
                emit(op("let", "to", "%d" + i, "value", "%s" + (base + i)));
            }
            stack.setLength(base);
            for (int i = 0; i < moved.length(); i++) {
                push(moved.charAt(i), "%d" + (i < take ? skip + i : i - take));
            }
        }

        static final String[] TESTS = {"eq", "ne", "lt", "ge", "gt", "le"};

        void instruction(int code) {
            switch (code) {
                case 0 -> {}
                case 1 -> push('A', NULL);
                case 2, 3, 4, 5, 6, 7, 8 -> push('I', integer(code - 3));
                case 9, 10 -> push('J', integer(code - 9));
                case 11, 12, 13 -> unknown('F');
                case 14, 15 -> unknown('D');
                case 16 -> push('I', integer(b[at + 1]));
                case 17 -> push('I', integer(s2(at + 1)));
                case 18 -> constant(u1(at + 1));
                case 19, 20 -> constant(u2(at + 1));
                case 21, 22, 23, 24, 25 -> load(u1(at + 1));
                case 46, 47, 48, 49, 50, 51, 52, 53 -> {
                    pop();
                    pop();
                    assume("array indexes stay in range");
                    unknown("IJFDAIII".charAt(code - 46));
                }
                case 54, 55, 56, 57, 58 -> store(u1(at + 1));
                case 79, 80, 81, 82, 84, 85, 86 -> {
                    pop();
                    pop();
                    pop();
                    assume("array indexes stay in range");
                }
                case 83 -> {
                    var value = pop();
                    pop();
                    pop();
                    assume("array indexes stay in range");
                    share(value);
                }
                case 87 -> pop();
                case 88 -> {
                    if ("JD".indexOf(top()) < 0) {
                        pop();
                    }
                    pop();
                }
                case 89, 90, 91, 92, 93, 94 -> {
                    boolean wide = "JD".indexOf(top()) >= 0;
                    int take = code < 92 || wide ? 1 : 2;
                    int below = code - (code < 92 ? 89 : 92);
                    boolean pair = below == 2 && "JD".indexOf(stack.charAt(stack.length() - take - 1)) >= 0;
                    dup(take, pair ? 1 : below);
                }
                case 95 -> {
                    dup(1, 1);
                    pop();
                }
                case 96, 97 -> math("add", "IJ".charAt(code - 96));
                case 100, 101 -> math("sub", "IJ".charAt(code - 100));
                case 104, 105 -> math("mul", "IJ".charAt(code - 104));
                case 98, 99, 102, 103, 106, 107, 110, 111, 114, 115 -> {
                    pop();
                    pop();
                    unknown(code % 2 == 0 ? 'F' : 'D');
                }
                case 108, 109, 112, 113 -> {
                    pop();
                    pop();
                    assume("divisors are not zero");
                    unknown(code % 4 == 0 ? 'I' : 'J');
                }
                case 116, 117 -> {
                    char kind = code == 116 ? 'I' : 'J';
                    var value = pop();
                    var type = kind == 'I' ? "i32" : "i64";
                    emit(op("sub", "to", push(kind), "type", type, "args", List.of(integer(0), value)));
                }
                case 118, 119 -> {
                    pop();
                    unknown(code == 118 ? 'F' : 'D');
                }
                case 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131 -> {
                    pop();
                    pop();
                    unknown(code % 2 == 0 ? 'I' : 'J');
                }
                case 132 -> increment(u1(at + 1), b[at + 2]);
                case 133 -> cast("i64", 'J');
                case 136 -> cast("i32", 'I');
                case 145 -> cast("i8", 'I');
                case 146 -> cast("u16", 'I');
                case 147 -> cast("i16", 'I');
                case 134, 135, 137, 138, 139, 140, 141, 142, 143, 144 -> {
                    pop();
                    // i2f i2d . l2f l2d f2i f2l f2d d2i d2l d2f
                    unknown("FD.FDIJDIJF".charAt(code - 134));
                }
                case 148 -> {
                    var right = pop();
                    var left = pop();
                    emit(op("compare", "to", push('I'), "args", List.of(left, right)));
                }
                case 149, 150, 151, 152 -> {
                    pop();
                    pop();
                    unknown('I');
                }
                case 153, 154, 155, 156, 157, 158 -> branch(TESTS[code - 153], pop(), integer(0));
                case 159, 160, 161, 162, 163, 164, 165, 166 -> {
                    var right = pop();
                    branch(TESTS[(code - 159) % 6], pop(), right);
                }
                case 167 -> jump(at + s2(at + 1));
                case 170, 171 -> choose();
                case 172, 173, 174, 175, 176, 177 -> {
                    var value = code == 177 ? null : pop();
                    if (method.is(SYNCHRONIZED)) {
                        emit(op("unlock", "of", monitor(ops)));
                    }
                    emit(value == null ? op("return") : op("return", "value", value));
                    ended = true;
                }
                case 178 -> {
                    var ref = method.owner.reference(u2(at + 1));
                    boolean library = declared(ref[0], ref[1]) == null;
                    if (library && kind(ref[2]) == 'A') {
                        // Such as System.out or Unit.INSTANCE.
                        object();
                    } else {
                        unknown(kind(ref[2]));
                    }
                }
                case 179 -> {
                    var ref = method.owner.reference(u2(at + 1));
                    var value = pop();
                    if (kind(ref[2]) == 'A') {
                        share(value);
                    }
                }
                case 180 -> read(method.owner.reference(u2(at + 1)));
                case 181 -> {
                    var ref = method.owner.reference(u2(at + 1));
                    var value = pop();
                    var name = field(ref[0], ref[1]);
                    emit(op("put", "of", pop(), "field", name, "type", flowType(ref[2]), "value", value));
                }
                case 182, 183, 184, 185 -> call(code, method.owner.reference(u2(at + 1)));
                case 186 -> dynamic();
                case 187 -> emit(op("new", "to", push('A')));
                case 188, 189 -> {
                    pop();
                    object();
                }
                case 190 -> {
                    pop();
                    unknown('I');
                }
                case 191 -> {
                    boolean caught = top() == 'E';
                    pop();
                    // An exception that was caught is thrown again.
                    emit(caught ? op("fail") : op("fail", "why", "exception"));
                    ended = true;
                }
                case 192 -> {
                    assume("casts succeed");
                    // The project's own types may have fields that the model describes.
                    if (classes.containsKey(method.owner.type(u2(at + 1)))) {
                        pop();
                        unknown('A');
                    }
                }
                case 193 -> {
                    pop();
                    unknown('I');
                }
                case 194 -> emit(op("lock", "of", pop()));
                case 195 -> emit(op("unlock", "of", pop()));
                case 196 -> wide();
                case 197 -> {
                    for (int n = u1(at + 3); n > 0; n--) {
                        pop();
                    }
                    object();
                }
                case 198, 199 -> branch(code == 198 ? "eq" : "ne", pop(), NULL);
                case 200 -> jump(at + s4(at + 1));
                default -> {
                    if (code >= 26 && code <= 45) {
                        load((code - 26) % 4);
                    } else if (code >= 59 && code <= 78) {
                        store((code - 59) % 4);
                    } else {
                        unsupported("uses bytecode " + code);
                    }
                }
            }
        }

        void assume(String why) {
            emit(op("assume", "why", why));
        }

        void jump(int target) {
            emit(op("jump", "to-block", go(target)));
            ended = true;
        }

        void constant(int i) {
            var value = method.owner.pool[i];
            if (value instanceof Integer n) {
                push('I', integer(n));
            } else if (value instanceof Long n) {
                push('J', integer(n));
            } else if (value instanceof Float) {
                unknown('F');
            } else if (value instanceof Double) {
                unknown('D');
            } else {
                object();
            }
        }

        void increment(int slot, int by) {
            var name = local(slot);
            emit(op("add", "to", name, "type", "i32", "args", List.of(name, integer(by))));
        }

        void wide() {
            int code = u1(at + 1), slot = u2(at + 2);
            if (code == 132) {
                increment(slot, s2(at + 4));
            } else if (code <= 25) {
                load(slot);
            } else {
                store(slot);
            }
        }

        void choose() {
            var keys = new ArrayList<Integer>();
            var targets = targets(at, keys);
            var value = pop();
            // Each test is a block of its own that falls through to the next.
            int next = go(targets.get(keys.size()));
            for (int i = keys.size() - 1; i >= 0; i--) {
                var test = op("eq", "to", "%test", "args", List.of(value, integer(keys.get(i))));
                next = block(List.of(test, op("branch", "if", "%test", "then", go(targets.get(i)), "else", next)));
            }
            emit(op("jump", "to-block", next));
            ended = true;
        }

        /** Something outside the method can reach the value from now on. */
        void share(String value) {
            emit(op("object", "to", "%shared"));
            emit(op("put", "of", "%shared", "field", "[]", "type", "ref", "value", value));
        }

        void read(String[] ref) {
            var of = pop();
            var name = field(ref[0], ref[1]);
            var found = declared(ref[0], ref[1]);
            char kind = kind(ref[2]);
            // A final lock is part of its object.
            if (found != null && found.is(FINAL) && ref[2].startsWith("L")
                    && (ref[2].equals("Ljava/lang/Object;") || isLock(ref[2].substring(1, ref[2].length() - 1)))) {
                emit(op("at", "to", push('A'), "of", of, "field", name));
                return;
            }
            emit(op("get", "to", push(kind), "of", of, "field", name, "type", flowType(ref[2])));
        }

        void dynamic() {
            int[] ref = (int[]) method.owner.pool[u2(at + 1)];
            int[] pair = (int[]) method.owner.pool[ref[1]];
            var descriptor = (String) method.owner.pool[pair[1]];
            for (int n = parameters(descriptor).size(); n > 0; n--) {
                pop();
            }
            // A lambda or a string. Running a lambda is a call of its own.
            object();
        }

        void call(int code, String[] ref) {
            var types = parameters(ref[2]);
            var args = new ArrayList<Object>();
            for (int i = 0; i < types.size(); i++) {
                args.add(0, pop());
            }
            if (code != 184) {
                args.add(0, pop());
            }
            String owner = ref[0], name = ref[1], result = returned(ref[2]);
            var full = owner.replace('/', '.') + "." + name;
            if (isLock(owner) && (name.equals("lock") || name.equals("unlock"))) {
                emit(op(name, "of", args.get(0)));
                return;
            }
            if (owner.equals("java/lang/Math") && "IJ".contains(result) && args.size() == 2 && math(name, types, args)) {
                return;
            }
            var target = classes.get(owner);
            Member callee = target == null ? null : lookup(target, name, ref[2]);
            if (callee != null && (code == 182 || code == 185)) {
                // The object may belong to any subclass in the project.
                var runs = new LinkedHashSet<Member>();
                for (var c : classes.values()) {
                    if (isSubclass(c, owner) && (c.flags & (INTERFACE | ABSTRACT)) == 0) {
                        runs.add(lookup(c, name, ref[2]));
                    }
                }
                boolean lambda = classes.values().stream().anyMatch(c -> c.lambdas.contains("L" + owner + ";"));
                if (runs.size() + (lambda ? 1 : 0) != 1) {
                    unsupported("calls " + full + ", which has " + (runs.isEmpty() ? "no" : "several")
                            + " implementations");
                    return;
                }
                boolean open = !callee.is(FINAL | PRIVATE) && (target.flags & FINAL) == 0;
                callee = runs.iterator().next();
                if (open) {
                    assume("only classes of the project override its methods");
                }
            }
            if (callee != null) {
                todo.add(callee);
                var op = op("call", "function", callee.id(), "args", args);
                if (!result.equals("V")) {
                    op.put("to", push(kind(result)));
                }
                emit(op);
                return;
            }
            if (!quiet(owner, name)) {
                unsupported("calls " + full);
                return;
            }
            if (!owner.startsWith("kotlin/jvm/internal/") && !name.equals("<init>")) {
                assume(full + " does not change the state or fail");
            }
            if (!result.equals("V")) {
                // Library methods in the list above return numbers, text or streams.
                unknown(kind(result));
            }
        }

        /** Math methods with a known meaning. */
        boolean math(String name, List<String> types, List<Object> args) {
            char kind = kind(types.get(0));
            var type = kind == 'I' ? "i32" : "i64";
            var exact = Map.of("addExact", "add", "subtractExact", "sub", "multiplyExact", "mul").get(name);
            if (kind(types.get(1)) != kind) {
                return false;
            }
            if (exact != null) {
                emit(op(exact + "-overflows", "to", "%test", "type", type, "args", args));
                var to = push(kind);
                fork(op("fail", "why", "integer overflow"), op(exact, "to", to, "type", type, "args", args));
                return true;
            }
            if (name.equals("min") || name.equals("max")) {
                emit(op(name.equals("min") ? "le" : "ge", "to", "%test", "args", args));
                var to = push(kind);
                fork(op("let", "to", to, "value", args.get(0)), op("let", "to", to, "value", args.get(1)));
                return true;
            }
            return false;
        }

        /** Run one of two operations and continue with the instruction after this one. */
        void fork(Map<String, Object> then, Map<String, Object> otherwise) {
            var before = ops;
            var sides = new ArrayList<Integer>();
            var next = new ArrayList<Object>();
            int join = fresh(next);
            for (var side : List.of(then, otherwise)) {
                ops = new ArrayList<>();
                sides.add(fresh(ops));
                emit(side);
                if (!side.get("op").equals("fail")) {
                    emit(op("jump", "to-block", join));
                }
            }
            ops = before;
            emit(op("branch", "if", "%test", "then", sides.get(0), "else", sides.get(1)));
            ops = next;
        }

        int fresh(List<Object> ops) {
            extra.add(ops);
            return index.size() + extra.size();
        }
    }

    // ---- Output ----

    static String json(Object value) {
        if (value instanceof Map<?, ?> map) {
            var parts = map.entrySet().stream().map(e -> json(e.getKey()) + ":" + json(e.getValue())).toList();
            return "{" + String.join(",", parts) + "}";
        }
        if (value instanceof List<?> list) {
            return "[" + String.join(",", list.stream().map(Lower::json).toList()) + "]";
        }
        if (value instanceof String text) {
            var out = new StringBuilder("\"");
            for (char c : text.toCharArray()) {
                out.append(c == '"' || c == '\\' ? "\\" + c : c < ' ' ? String.format("\\u%04x", (int) c) : c);
            }
            return out.append('"').toString();
        }
        return String.valueOf(value);
    }
}
