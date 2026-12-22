package cases;

import java.util.List;
import java.util.concurrent.locks.Lock;
import java.util.concurrent.locks.ReentrantLock;
import java.util.function.IntSupplier;

/** Methods that take 10 from an account, in many shapes. */
// host: Account
public class Account extends Base {
    static final class LowException extends RuntimeException {
        LowException(String text) {
            super(text);
        }
    }

    static final class Box {
        int n;
        int other;
    }

    interface Rule {
        boolean allows(int n);
    }

    static final class Limit implements Rule {
        @Override
        public boolean allows(int n) {
            return n >= 10;
        }
    }

    interface Audit {
        void record(int n);
    }

    static final class Quiet implements Audit {
        @Override
        public void record(int n) {}
    }

    static final class Loud implements Audit {
        @Override
        public void record(int n) {
            System.out.println(n);
        }
    }

    interface Callback {
        void run();
    }

    static final class Nothing implements Callback {
        @Override
        public void run() {}
    }

    private int n;
    private int calls;
    private final Object monitor = new Object();
    private final Lock lock = new ReentrantLock();
    private Object changing = new Object();
    private Account other;
    private Box box = new Box();
    private Rule rule = new Limit();
    private Audit audit = new Quiet();
    private Callback callback = () -> n = 0;
    private IntSupplier supplier = () -> n = 0;
    private int[] list = new int[4];
    private List<Integer> items = List.of();
    private static Account shared;

    // expect: proved every access holds the lock of the receiver
    synchronized boolean locked() {
        if (n < 10) return false;
        n -= 10;
        return true;
    }

    // expect: proved every access holds the lock monitor
    boolean lockedBlock() {
        synchronized (monitor) {
            if (n < 10) return false;
            n -= 10;
            return true;
        }
    }

    // expect: proved every access holds the lock lock
    boolean lockedField() {
        lock.lock();
        try {
            if (n < 10) return false;
            n -= 10;
            return true;
        } finally {
            lock.unlock();
        }
    }

    // expect: proved concurrent calls may interleave
    boolean split() {
        synchronized (this) {
            if (n < 10) return false;
        }
        synchronized (this) {
            n -= 10;
        }
        return true;
    }

    // expect: unsupported cannot tell which lock is used
    boolean changingLock() {
        synchronized (changing) {
            return true;
        }
    }

    // expect: wrong guard
    boolean wrongGuard() {
        if (n < 11) return false; // here
        n -= 10;
        return true;
    }

    // expect: wrong update
    boolean wrongUpdate() {
        if (n < 10) return false;
        n -= 9; // here
        return true;
    }

    // expect: proved
    boolean elsewhere() {
        if (n < 10) return false;
        n -= 10;
        calls++;
        other.calls = 3;
        box.n = 3;
        list[0] = 3;
        return true;
    }

    // expect: unsupported a write to n through another reference
    boolean alias() {
        if (n < 10) return false;
        n -= 10;
        other.n = 3;
        return true;
    }

    // expect: unsupported a write to n through another reference
    boolean aliasParameter(Account account) {
        account.n = 3;
        return true;
    }

    // expect: unsupported a write to n through another reference
    boolean aliasStatic() {
        shared.n = 3;
        return true;
    }

    // expect: unsupported a new object becomes reachable
    boolean escape() {
        Account copy = new Account();
        shared = copy;
        copy.n = 3;
        return true;
    }

    // expect: proved
    boolean hidden() {
        if (n < 10) return false;
        n -= 10;
        super.n = 3;
        return true;
    }

    // expect: proved
    boolean inherited() {
        if (n < 10) return false;
        n -= 10;
        count();
        return true;
    }

    // expect: proved
    boolean copied() {
        Box copy = new Box();
        copy.n = n;
        if (copy.n < 10) return false;
        copy.n -= 10;
        n = copy.n;
        return true;
    }

    // expect: proved only classes of the project override its methods
    boolean oneImplementation() {
        if (!rule.allows(n)) return false;
        n -= 10;
        return true;
    }

    // expect: unsupported calls cases.Account$Audit.record, which has several implementations
    boolean severalImplementations() {
        audit.record(n);
        return true;
    }

    // expect: unsupported calls cases.Account$Callback.run, which has several implementations
    boolean lambda() {
        callback.run();
        return true;
    }

    // expect: unsupported calls java.util.function.IntSupplier.getAsInt
    boolean libraryLambda() {
        return supplier.getAsInt() == 0;
    }

    // expect: unsupported calls java.util.List.size
    boolean collection() {
        return items.size() == 0;
    }

    // expect: proved
    boolean loop() {
        if (n < 10) return false;
        for (int i = 0; i < 10; i++) n--;
        return true;
    }

    // expect: unsupported a loop that can run more than 32 times
    boolean unbounded(int k) {
        if (n < 10) return false;
        n -= 10;
        for (int i = 0; i < k; i++) calls++;
        return true;
    }

    // expect: proved a call the model refuses may fail (exception)
    void thrown() {
        if (n < 10) throw new LowException("only " + n);
        n -= 10;
    }

    // expect: wrong failure
    void thrownLate() {
        if (n <= 10) throw new LowException("only " + n); // here
        n -= 10;
    }

    // expect: proved every access holds the lock of the receiver
    synchronized void thrownLocked() {
        if (n < 10) throw new IllegalStateException();
        n -= 10;
    }

    // expect: proved
    boolean caught() {
        try {
            thrown();
            return true;
        } catch (Throwable e) {
            return false;
        }
    }

    // expect: wrong guard
    boolean caughtWrong() {
        try {
            thrown();
        } catch (Throwable e) {
            calls++;
        }
        return true; // here
    }

    // expect: unsupported catches cases.Account$LowException
    boolean caughtByType() {
        try {
            thrown();
            return true;
        } catch (LowException e) {
            return false;
        }
    }

    // expect: wrong update
    void cleanup() {
        try {
            thrown();
        } finally {
            if (n < 10) n = 0; // here
        }
    }

    // expect: wrong update
    boolean truncated() {
        if (n < 10) return false;
        n = (byte) (n - 10); // here
        return true;
    }

    // expect: proved
    boolean widened() {
        long left = (long) n - 10L;
        if (left < 0) return false;
        n = (int) left;
        return true;
    }

    // expect: proved
    boolean exact() {
        if (n < 10) return false;
        n = Math.max(Math.subtractExact(n, 10), 0);
        return true;
    }

    // expect: wrong failure
    boolean overflow() {
        if (n < 10) return false;
        n = Math.addExact(n, Integer.MAX_VALUE); // here
        return true;
    }

    // expect: proved
    boolean choice(int kind) {
        switch (kind) {
            case 1:
                return take(5, 5);
            case 2:
            case 3:
                return take(10, 0);
            default:
                return take(0, 10);
        }
    }

    // expect: proved
    boolean sparse(int kind) {
        int by =
                switch (kind) {
                    case -1000 -> 1;
                    case 1000 -> 2;
                    default -> 3;
                };
        return take(by, 10 - by);
    }

    // expect: proved
    boolean printed() {
        if (n < 10) return false;
        n -= 10;
        System.out.println("now " + n);
        String text = String.valueOf(n);
        double half = n / 2.0;
        System.out.printf("%s %f%n", text, half);
        return true;
    }

    // expect: proved
    boolean expression() {
        int before;
        boolean enough = (before = n) >= 10 && !(n < 10);
        n = enough ? before - 10 : before;
        return enough;
    }

    // expect: unsupported calls nest too deeply
    boolean recursive() {
        return recursive();
    }

    private boolean take(int a, int b) {
        if (n < a + b) return false;
        n -= a;
        this.n -= b;
        return true;
    }

    // expect: unsupported ambiguous method Account.overloaded
    boolean overloaded(int k) {
        return true;
    }

    boolean overloaded(long k) {
        return true;
    }
}

class Base {
    int n;
    int counter;

    void count() {
        counter++;
    }
}
