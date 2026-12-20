import { mount } from 'svelte';
import App from './App.svelte';
import DiffWindow from './DiffWindow.svelte';
import PreferencesWindow from './PreferencesWindow.svelte';
import ToolWindow from './ToolWindow.svelte';
import { diffWindowParams } from './lib/diff/window';
import { platform } from './lib/platform';
import { isPreferencesWindow } from './lib/settings/window';
import { toolParams } from './lib/tools/windows';
import './app.css';

// For styles that differ per platform (scrollbars).
document.documentElement.dataset.platform = platform;

const target = document.getElementById('app')!;
const diff = diffWindowParams(location.search);
const tool = toolParams(location.search);

export default diff
  ? mount(DiffWindow, { target, props: { params: diff } })
  : tool
    ? mount(ToolWindow, { target, props: { params: tool } })
    : isPreferencesWindow(location.search)
      ? mount(PreferencesWindow, { target })
      : mount(App, { target });
