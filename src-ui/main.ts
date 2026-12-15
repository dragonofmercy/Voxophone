import "./app.css";
import { createApp } from "vue";
import { i18n } from "./lib/i18n";
import { view } from "./lib/state";
import App from "./views/App.vue";
import Settings from "./views/Settings.vue";

// No browser context menu, except in inputs and selectable text (copy/paste). Dev tools stay reachable with Ctrl+Shift+I in dev.
document.addEventListener("contextmenu", (e) => {
    if (!(e.target instanceof Element && e.target.closest("input, .selectable"))) e.preventDefault();
});

const app = createApp(view === "settings" ? Settings : App);
app.use(i18n);
app.mount("#app");

export default app;
