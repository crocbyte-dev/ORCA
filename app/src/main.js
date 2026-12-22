import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { toast } from './lib/state.svelte.js';

// Show unexpected errors instead of failing silently (also helps when reporting a bug).
// ResizeObserver's "loop completed with undelivered notifications" is a harmless browser notice, not an error
addEventListener('error', (e) => !/ResizeObserver loop/.test(e.message ?? '') && toast(`Something went wrong: ${e.message}`, true));
addEventListener('unhandledrejection', (e) => toast(`Something went wrong: ${e.reason?.message ?? e.reason}`, true));

mount(App, { target: document.getElementById('app') });
