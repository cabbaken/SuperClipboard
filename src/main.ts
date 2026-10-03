import { createApp } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import App from './App.vue';
import SidePanel from './SidePanel.vue';
import './style.css';

const sidePanel = isTauri() ? getCurrentWindow().label === 'side' : new URL(location.href).searchParams.get('panel') === 'side';
document.documentElement.dataset.panel = sidePanel ? 'side' : 'main';
createApp(sidePanel ? SidePanel : App).mount('#app');
