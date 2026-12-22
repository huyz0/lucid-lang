import * as ledger from "./bank-ledger";

// @qedo.part Bank
export function debit(value: number): number {
  return ledger.subtractFunds(value) - 1;
}

export function credit(value: number): number {
  return ledger.addFunds(value) + 1;
}
