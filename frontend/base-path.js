/** @param {string} value */
function normalizeBasePath(value) {
    const segment = value.trim().replace(/^\/+|\/+$/g, "");
    return segment ? `/${segment}` : "";
}

/** @param {Record<string, string | undefined>} env */
export function configuredBasePath(env) {
    const explicit = normalizeBasePath(env.BASE_PATH ?? "");
    const publicUrl = env.PUBLIC_BASE_URL?.trim();
    const parsedPublicUrl = publicUrl ? new URL(publicUrl) : null;
    if (
        parsedPublicUrl &&
        !["http:", "https:"].includes(parsedPublicUrl.protocol)
    ) {
        throw new Error("PUBLIC_BASE_URL must be an absolute HTTP(S) URL");
    }
    if (parsedPublicUrl?.search || parsedPublicUrl?.hash) {
        throw new Error("PUBLIC_BASE_URL must not contain a query or fragment");
    }
    const fromPublicUrl = parsedPublicUrl
        ? normalizeBasePath(parsedPublicUrl.pathname)
        : "";

    if (explicit && publicUrl && explicit !== fromPublicUrl) {
        throw new Error(
            `BASE_PATH (${explicit}) does not match PUBLIC_BASE_URL path (${fromPublicUrl})`,
        );
    }
    return explicit || fromPublicUrl;
}
