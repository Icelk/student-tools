export function backendFetch(
    url: string,
    init?: RequestInit,
): Promise<Response> {
    let base = location.hostname === "locahost" ? "http://localhost:8080/api/" : "/api/"
    return fetch(`${base}${url}`, init)
}
