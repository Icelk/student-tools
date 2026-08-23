import createClient from "openapi-fetch";
import type { paths } from "$lib/api/schema";
import { base } from "$app/paths";

export const BASE_URL = `${base}/`;
export function appPath(path = ""): string {
    return `${BASE_URL}${path.replace(/^\/+/, "")}`;
}

export const api = createClient<paths>({
    baseUrl: `${base}/api/v1`,
    credentials: "same-origin",
});

api.use({
    onResponse({ response }) {
        if (
            response.status === 401 &&
            !window.location.pathname.startsWith(appPath("login/"))
        ) {
            window.location.replace(appPath("login/"));
        }
        return response;
    },
});

export function errorMessage(error: unknown): string {
    if (error && typeof error === "object" && "message" in error) {
        return String(error.message);
    }
    return "Request failed.";
}
