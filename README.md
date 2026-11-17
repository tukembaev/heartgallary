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

Style paths are not part of that startup. After the migrations, load the stub with:

```bash
psql "postgres://heart:heart@localhost:5432/heartgallery" -f services/catalog/seed/paths.sql
```

The file is safe to run again: a path slug that already exists is left as it is. Replace the stub rows when the real lessons are ready.

A path is `style_paths` (`slug`, `title_ru`, `blurb_ru`, `map_theme` of `curve`, `drift`, or `grid`, optional `genre_id`). Sections are `path_sections` (`position`, `title_ru`). Points are `path_nodes`:

- `kind`: `topic`, `painting`, `artist`, `guide`, or `test` (the test is the last point of the section)
- `title_ru`, `body_md`
- `artwork_ids` and `artist_ids`: uuid arrays, empty until you attach catalog rows
- `questions`: JSON array, only needed on a test

One test question looks like this. `correct_option_id` stays in the database. The API removes it before the question is sent to the browser.

```json
[{
  "prompt": "Материал готовится",
  "explanation": "Материал готовится",
  "correct_option_id": "a",
  "options": [
    {"id": "a", "label": "Да"},
    {"id": "b", "label": "Нет"}
  ]
}]
```

`path_reward_tiers` is the style reward track. `xp_required` is the threshold. `kind` is `coins`, `shards`, `frame`, `title`, or `trail_pack`. Lesson, practice, and exam rewards come from `paths.lesson`, `paths.practice`, and `paths.exam` in `config/economy.v1.yaml`. Unlock sizes come from `unlocks` in the same file. Daily quest amounts come from `quests`.

Compose sets `ADMIN_EMAIL=curator@heartgallery.local` and `ADMIN_NICK=curator`. Startup creates that admin user (role `admin`, not a guest) when `ADMIN_EMAIL` is set. If `ADMIN_EMAIL` is unset, the seed is skipped and the API still boots. Magic-link mail goes to Mailpit (`SMTP_HOST=mailpit`, `SMTP_PORT=1025`).

`GET /health` returns `{"ok":true}`. Other HTTP routes answer `501` with `{"error":"not_implemented","op":"..."}` until their handlers are filled in. Mutating calls will take an `Idempotency-Key` header. Rewards are decided on the server. The session cookie name is `hg_session`.

## Later commands

Catalog ingest and the pure game engines live outside this foundation:

```bash
cargo run --manifest-path services/catalog/Cargo.toml -- fetch
cargo test --manifest-path crates/heart-domain/Cargo.toml
```
