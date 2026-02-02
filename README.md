# Vane — Smart Wardrobe Assistant

Backend (Rust/Axum) and frontend (React/Vite) for a local wardrobe assistant with Ollama-powered outfit suggestions.

## Backend (Rust)

- **Framework:** Axum
- **DB:** SQLite via SQLx
- **LLM:** Ollama (ollama-rs) at `localhost:11434`

### Run

```bash
cd backend
cp .env.example .env   # optional
cargo run
```

- Health: `GET http://127.0.0.1:3000/health`
- DB file: `data/vane.db` (created on first run)
- **Image uploads:** `POST /uploads` (multipart `file`); files stored in `UPLOAD_DIR` (default `data/uploads`). `GET /uploads/:filename` serves them.
- **Weather:** `GET /weather?lat=&lon=` — current conditions from [Open-Meteo](https://open-meteo.com/) (free, no API key). Default location: `WEATHER_LAT`, `WEATHER_LON` in `.env`, or Berlin (52.52, 13.41).

### Migrations

```bash
cd backend
sqlx migrate run
```

### Building without a DB (SQLx offline)

If `cargo build` fails with "unable to open database file", SQLx is trying to verify queries at compile time. Either:

1. **Use offline mode (recommended):** set `SQLX_OFFLINE=true` in `.env`. The repo includes a `.sqlx/` cache. After changing SQL in handlers, run `cargo sqlx prepare` (with a working `DATABASE_URL`) and commit `.sqlx/`.
2. Or run `cargo build` with `DATABASE_URL` pointing to an existing DB that has migrations applied.

## Frontend (React + Vite)

- **Stack:** React 19, TypeScript, Vite, Tailwind CSS, Lucide icons, React Router.
- **Views:** Dashboard (Outfit of the Day + Weather widget), Closet (wardrobe items).

### Run

```bash
cd frontend
npm install
npm run dev
```

- App: http://localhost:5173
- Backend API: set `VITE_API_URL` in `.env.local` (default `http://127.0.0.1:3000`). Copy from `frontend/.env.example` if needed.
