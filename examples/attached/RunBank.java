public class RunBank {
    public static void main(String[] args) {
        Bank bank = new Bank();
        for (int teller : new int[] {1, 2, 1, 2}) {
            bank.transfer(teller);
        }
    }
}
