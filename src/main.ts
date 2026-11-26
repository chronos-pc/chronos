import '@fontsource-variable/inter';
import './styles/tokens.css';
import './styles/themes.css';
import './styles/base.css';
import { mount } from 'svelte';
import App from './App.svelte';
import Notice from './components/Notice.svelte';
import { applyLang } from './lib/i18n.svelte';
import { applyTheme, savedTheme } from './lib/theme';

// Before the first paint: the window opens in the chosen colors.
applyTheme(savedTheme());
applyLang();

const target = document.getElementById('app');
if (!target) throw new Error('Élément #app introuvable');

// The notification card has its own small window (see src-tauri/src/notices.rs).
const isNotice = location.hash === '#notice';

export default mount(isNotice ? Notice : App, { target });
