import VueI18nPlugin from "@intlify/unplugin-vue-i18n/vite";
import tailwindcss from "@tailwindcss/vite";
import vue from "@vitejs/plugin-vue";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// https://vite.dev/config/
export default defineConfig({
    // The catalogs are precompiled at build time and the production build uses the runtime-only vue-i18n: no eval / new Function (strict CSP).
    plugins: [vue(), tailwindcss(), VueI18nPlugin({ include: fileURLToPath(new URL("./src-ui/locales/**", import.meta.url)), fullInstall: false })],
    clearScreen: false,
    server: { port: 5173, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
});
