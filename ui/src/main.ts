import { mount } from 'svelte';
import App from './App.svelte';
import DiffWindow from './DiffWindow.svelte';
import { diffWindowParams } from './lib/diff/window';
import './app.css';

const target = document.getElementById('app')!;
const diff = diffWindowParams(location.search);

export default diff ? mount(DiffWindow, { target, props: { params: diff } }) : mount(App, { target });
