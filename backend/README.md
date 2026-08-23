# Budget backend

Standalone Poem and `poem-openapi` HTTP server backed by PostgreSQL through SQLx. The release binary embeds and serves the prerendered frontend at `/`; `/api/v1/` serves the JSON API.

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

To host at a subpath such as `/budget`, set the same normalized `BASE_PATH` while building the frontend and while running the backend:

```sh
cd frontend
BASE_PATH=/budget deno task build
cd ../backend
SQLX_OFFLINE=true cargo build --release
BASE_PATH=/budget PUBLIC_BASE_URL=https://example.com/budget ./target/release/budget-backend
```

`BASE_PATH` may be empty for root hosting. `PUBLIC_BASE_URL` must be the externally visible application URL, including the subpath; it is used in emailed links. The session cookie is scoped to the configured path.

SMTP is optional. When `SMTP_HOST` and `SMTP_FROM` are both unset, login, account-deletion, and household-invitation links are printed to the backend terminal. Set both variables to enable email delivery.

Release builds limit each recipient to three emails per one-minute window. Debug builds do not apply an email rate limit.

Category suggestions are stored per month and are never represented as zero-value budget items. Viewing a month copies the immediately preceding month's suggestions into it idempotently. The template endpoint and edit-page action add the built-in default category set without copying amounts or comments.

## Legacy import

After configuring `DATABASE_URL`, run:

```sh
cargo run --bin import-legacy -- budget-data budget-accounts
```

The importer searches recursively, converts SEK to integer öre, imports account emails, categories and flags, and reconstructs two-person households from sharing metadata. It is safe to rerun because imported source paths are unique.

## Frontend API generation

From `frontend/`, `deno task api:rebuild` writes the OpenAPI document and regenerates `src/lib/api/schema.d.ts` with `openapi-typescript`. Calls use `openapi-fetch`, so paths, request bodies, and responses stay checked against the schema.
