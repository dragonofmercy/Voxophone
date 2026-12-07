import "./app.css";
import { createApp } from "vue";
import { view } from "./lib/state";
import Accounts from "./views/Accounts.vue";
import App from "./views/App.vue";
import Settings from "./views/Settings.vue";

// No browser context menu, except in inputs and selectable text (copy/paste). Dev tools stay reachable with Ctrl+Shift+I in dev.
document.addEventListener("contextmenu", (e) => {
  if (!(e.target instanceof Element && e.target.closest("input, .selectable"))) e.preventDefault();
});

const app = createApp(view === "accounts" ? Accounts : view === "settings" ? Settings : App);
app.mount("#app");

export default app;
