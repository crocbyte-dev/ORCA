import '../app.css';
import { mount } from 'svelte';
import Phone from './Phone.svelte';

mount(Phone, { target: document.getElementById('app') });
if ('serviceWorker' in navigator) navigator.serviceWorker.register('/phone-sw.js').catch(() => {});
