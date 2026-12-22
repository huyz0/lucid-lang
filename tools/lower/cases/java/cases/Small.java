package cases;

// host: Small
public final class Small {
    private byte alice = 10;
    private byte bob = 120;

    // expect: wrong update
    boolean transfer() {
        if (alice < 10) return false;
        alice -= 10;
        bob += 10; // here
        return true;
    }

    // expect: wrong failure
    void checked() {
        if (alice < 10) return;
        if (bob > 117) throw new ArithmeticException(); // here
        alice -= 10;
        bob += 10;
    }
}
