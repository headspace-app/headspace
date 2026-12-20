<script lang="ts">
  // The Preferences window. Escape closes it (unless a shortcut is being recorded or the
  // sign-in dialog is open); the sign-in dialog opens here for Accounts.
  import SignInDialog from './lib/accounts/SignInDialog.svelte';
  import PreferencesView from './lib/settings/PreferencesView.svelte';
  import ToolFrame from './lib/tools/ToolFrame.svelte';
</script>

<ToolFrame>
  <PreferencesView />
</ToolFrame>
<SignInDialog />
