export function backendFetch(
    url: string,
    init?: RequestInit,
): Promise<Response> {
    let base = location.hostname === "localhost" ? "http://localhost:8080/budget/" : "/budget/"
    return fetch(`${base}${url}`, init)
}
