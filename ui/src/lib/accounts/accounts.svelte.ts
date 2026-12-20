// Signed-in accounts (the list lives in Rust; tokens in the system's password store) and the
// sign-in dialog's state. The dialog (SignInDialog.svelte) is mounted in App and in the
// Preferences window.
import * as ipc from '../ipc';
import type { Account } from '../ipc';
import { broadcast } from '../sync';

class AccountsState {
  list = $state<Account[]>([]);
  browserSignIn = $state(false);
  loaded = $state(false);
  /** Open the sign-in dialog, optionally for a GitHub Enterprise host. */
  signIn = $state<{ host: string } | null>(null);
  /** Bumped when accounts change, so views that use them reload. */
  version = $state(0);

  async refresh() {
    const r = await ipc.accountsList();
    this.list = r.accounts;
    this.browserSignIn = r.browserSignIn;
    this.loaded = true;
  }

  added(account: Account) {
    this.list = [...this.list.filter((a) => a.id !== account.id), account];
    this.version++;
    broadcast('accounts', null);
  }

  async remove(id: string) {
    await ipc.accountRemove(id);
    this.list = this.list.filter((a) => a.id !== id);
    this.version++;
    broadcast('accounts', null);
  }

  forHost(host: string): Account | undefined {
    return this.list.find((a) => a.host === host.toLowerCase());
  }
}

export const accounts = new AccountsState();

/** GitHub's page for a new token with the scopes Headspace uses. */
export function tokenPage(host: string): string {
  return `https://${host}/settings/tokens/new?scopes=repo,read:org&description=Headspace`;
}
