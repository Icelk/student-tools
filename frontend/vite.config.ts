import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vite";
const configuredBase = process.env.BASE_PATH?.trim() ?? "";
const base = configuredBase === "/" ? "" : `/${configuredBase.replace(/^\/+|\/+$/g, "")}`;
export default defineConfig({
    plugins: [sveltekit()],
    server: {
        proxy: {
            [`${base}/api/`]: "http://localhost:8080",
        },
        watch: {
            usePolling: true,
        },
    },
});
