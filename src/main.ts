import { createApp } from 'vue';
import { createPinia } from 'pinia';

import App from './App.vue';
import { router } from './router';
import { initializeDatabase } from './services/db';
import { useThemeStore } from './stores/themeStore';
import './assets/styles.css';

const pinia = createPinia();
const app = createApp(App);

app.use(pinia).use(router);
useThemeStore(pinia).initializeTheme();
void initializeDatabase();
app.mount('#app');
