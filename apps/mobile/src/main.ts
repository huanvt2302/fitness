import { mount } from 'svelte';

import './app.css';
import App from './App.svelte';
import { settings } from './lib/settings.svelte';

const target = document.getElementById('app');
if (!target) throw new Error('missing #app');
await settings.start();
target.replaceChildren();
mount(App, { target });
