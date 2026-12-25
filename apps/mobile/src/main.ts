import { mount } from 'svelte';

import './app.css';
import App from './App.svelte';
import { watchProblems } from './lib/problems';
import { settings } from './lib/settings.svelte';

const target = document.getElementById('app');
if (!target) throw new Error('missing #app');
watchProblems();
await settings.start();
target.replaceChildren();
mount(App, { target });
