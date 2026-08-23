import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig, loadEnv } from "vite";
import { configuredBasePath } from "./base-path.js";

export default defineConfig(({ mode }) => {
    const base = configuredBasePath(loadEnv(mode, ".", ""));
    return {
        plugins: [sveltekit()],
        server: {
            proxy: {
                [`${base}/api/`]: "http://localhost:8080",
            },
            watch: {
                usePolling: true,
            },
        },
    };
});
