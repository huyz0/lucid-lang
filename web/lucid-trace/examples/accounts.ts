import { initialAlice } from "./bank-state";

// @lucid.part Bank
export class Account {
  constructor(public balance: number) {}
}

export class Book {
  readonly accounts: Map<number, Account> = new Map([
    [1, new Account(initialAlice)],
    [2, new Account(0)],
  ]);

  openAccount(id: number): boolean {
    if (!Number.isSafeInteger(id) || id <= 2 || this.accounts.has(id)) return false;
    this.accounts.set(id, new Account(0));
    return true;
  }

  closeAccount(id: number): boolean {
    if (!Number.isSafeInteger(id) || id <= 2 || !this.accounts.has(id)) return false;
    if (this.accounts.get(id)!.balance !== 0) return false;
    this.accounts.delete(id);
    return true;
  }
}
