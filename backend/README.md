# Budget backend

Standalone Poem and `poem-openapi` HTTP server backed by PostgreSQL through SQLx. The release binary embeds the prerendered frontend and serves both it and the JSON API.

Copy `.env.example` to `.env`, start PostgreSQL with `docker compose up -d`, then run `cargo run --bin budget-backend`. API documentation is served at `/api/v1/docs` and its specification at `/api/v1/openapi.json`.

## Production build

Build the static SvelteKit frontend before compiling the backend so `rust-embed` can include `frontend/build` in the executable:

```sh
cd frontend
deno task build
cd ../backend
SQLX_OFFLINE=true cargo build --release
```

The resulting `backend/target/release/budget-backend` is self-contained: it serves the frontend files and API on `BIND_ADDRESS`. The reverse proxy only needs to forward the application path to that address; no separate frontend file server is required.

When the public application is `/budget` but the reverse proxy strips that prefix before forwarding, build and run it like this:

```sh
cd frontend
PUBLIC_BASE_URL=https://example.com/budget/ deno task build
cd ../backend
SQLX_OFFLINE=true cargo build --release
PUBLIC_BASE_URL=https://example.com/budget/ ./target/release/budget-backend
```

`PUBLIC_BASE_URL` describes what the browser sees. It supplies the external origin for CORS, `/budget` for frontend links, cookies and OpenAPI, and the full base URL for emailed links. A trailing slash is accepted.

`BASE_PATH` describes what Poem receives after proxy rewriting. Leave it empty when `/budget` is stripped, as in the example above. If the proxy preserves `/budget`, set `BASE_PATH=/budget` when running the backend instead.

SMTP is optional. When `SMTP_HOST` and `SMTP_FROM` are both unset, login, account-deletion, and household-invitation links are printed to the backend terminal. Set both variables to enable email delivery.

Release builds limit each recipient to three emails per one-minute window. Debug builds do not apply an email rate limit.

Category suggestions are stored per month and are never represented as zero-value budget items. Viewing a month copies the immediately preceding month's suggestions into it idempotently. The template endpoint and edit-page action add the built-in default category set without copying amounts or comments.

## Frontend API generation

From `frontend/`, `deno task api:rebuild` writes the OpenAPI document and regenerates `src/lib/api/schema.d.ts` with `openapi-typescript`. Calls use `openapi-fetch`, so paths, request bodies, and responses stay checked against the schema.
