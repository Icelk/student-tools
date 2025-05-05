export const BASE_URL = "/budget/";
export function backendFetch(
    url: string,
    init?: RequestInit,
): Promise<Response> {
    let base = location.hostname === "localhost" && false
        ? `http://localhost:8080${BASE_URL}`
        : BASE_URL;
    return fetch(`${base}${url}`, init);
}
