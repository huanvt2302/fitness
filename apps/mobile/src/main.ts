import { mount } from 'svelte';

import './app.css';
import App from './App.svelte';
import { locale } from './lib/i18n';

const target = document.getElementById('app');
if (!target) throw new Error('missing #app');
document.documentElement.lang = locale;
target.replaceChildren();
mount(App, { target });
