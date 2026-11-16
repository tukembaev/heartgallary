# Heart Gallery

Russian-language PWA: art quizzes, coins (Монеты), shards (Осколки), energy, packs, a collection, and a personal museum. The browser calls this API. Museum catalogs are loaded on the server.

The first version is local: guest sessions and email magic links, without payments.

## Run

```bash
docker compose up --build
```

- Web: http://localhost:5173
- API health: http://localhost:8080/health
- Mailpit: http://localhost:8025

Postgres is `heartgallery` on port 5432, user `heart`, password `heart`. On startup the API applies `migrations/` and reads `config/economy.v1.yaml`.

Compose sets `ADMIN_EMAIL=curator@heartgallery.local` and `ADMIN_NICK=curator`. Startup creates that admin user (role `admin`, not a guest) when `ADMIN_EMAIL` is set. If `ADMIN_EMAIL` is unset, the seed is skipped and the API still boots. Magic-link mail goes to Mailpit (`SMTP_HOST=mailpit`, `SMTP_PORT=1025`).

`GET /health` returns `{"ok":true}`. Other HTTP routes answer `501` with `{"error":"not_implemented","op":"..."}` until their handlers are filled in. Mutating calls will take an `Idempotency-Key` header. Rewards are decided on the server. The session cookie name is `hg_session`.

## Later commands

Catalog ingest and the pure game engines live outside this foundation:

```bash
cargo run --manifest-path services/catalog/Cargo.toml -- fetch
cargo test --manifest-path crates/heart-domain/Cargo.toml
```
