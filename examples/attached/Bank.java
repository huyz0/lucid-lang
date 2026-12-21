// A plain Java implementation with no dependency on Lucid.
public final class Bank {
    private int alice = 30;
    private int bob;

    public void reset(int from, int to) {
        this.alice = from;
        this.bob = to;
    }

    public int[] observe() {
        return new int[] {this.alice, this.bob};
    }

    public boolean transfer(int teller) {
        if (this.alice < 10) return false;
        this.alice -= 10;
        this.bob += 10;
        return true;
    }
}
