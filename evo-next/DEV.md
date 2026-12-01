# Local development (no Sixserver)

One script runs MySQL 5.7 (Docker), the Rust backend and the Vite frontend, seeded with
players and match history. Requires `docker`, `cargo`, `node`/`npm`, `curl`, `jq`.

```bash
./evo-next/dev.sh up        # db + backend + seed + frontend, idempotent
./evo-next/dev.sh help      # all commands and env vars
```

App: http://localhost:5173 (Vite proxies `/api` to the backend on port 8090).

## Dev credentials (LOCAL DEV ONLY)

| User | Password | Role |
|---|---|---|
| `devadmin` | `devpass1234` | admin |
| `cr7`, `messi`, `ronaldinho`, `zidane`, `maradona`, `pele`, `cruyff`, `xavi` | `devpass1234` | player |
| MySQL `root` (127.0.0.1:33306, db `evo`) | `devroot` | database |

These are public defaults. Never reuse them anywhere real. Override with `DEV_PASSWORD`
and `DEV_DB_PASSWORD`. The legacy `Admin` row from `setup/dbinit.sql` has an unknown
password, which is why the dev admin is `devadmin`.

## Testing tournaments end to end

1. Log in as `devadmin`, then Admin, new tournament; or run `./evo-next/dev.sh tournament-demo`
   (creates and draws "Demo Cup": 2 groups, 2 qualifiers, 1 leg).
2. Enter results by hand in the admin screen, or simulate a Sixserver game and let the
   linker pick it up (every 5s in dev):
   ```bash
   ./evo-next/dev.sh sim-match cr7 messi 2 1   # first player is home
   ```
   The pending fixture between those two players becomes `played` with source `auto`.
   Knockout fixtures ignore draws, as the linker does in production.

Simulate the online-players counter that Sixserver normally writes every 60s:
```bash
./evo-next/dev.sh set-online 12
```

Other commands: `status`, `logs [backend|frontend|db]`, `down [--keep-db]`, `reset`.
State (pids, logs) lives in `evo-next/.dev/` (git-ignored).

## Backend tests

The integration tests need a throwaway MySQL with the legacy schema:

```bash
docker run -d --name evo-test-db -e MYSQL_ROOT_PASSWORD=test -e MYSQL_DATABASE=evo_test \
  -p 127.0.0.1:33307:3306 -v "$PWD/setup:/docker-entrypoint-initdb.d:ro" mysql:5.7
cd evo-next/backend
TEST_DATABASE_URL=mysql://root:test@127.0.0.1:33307/evo_test cargo test
docker rm -f evo-test-db
```

Without `TEST_DATABASE_URL` the integration tests skip themselves.
