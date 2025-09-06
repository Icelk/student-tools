export const BASE_URL = import.meta.env.DEV ? "/" : API_BASE_URL;
export const API_BASE_URL = "/budget/";
export function backendFetch(
    url: string,
    init?: RequestInit,
): Promise<Response> {
    let base = location.hostname === "localhost" && false
        ? `http://localhost:8080${API_BASE_URL}`
        : API_BASE_URL;
    return fetch(`${base}${url}`, init);
}
