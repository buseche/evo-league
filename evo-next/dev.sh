#!/usr/bin/env bash
# Local dev environment for evo-next: MySQL 5.7 + backend + Vite, seeded, no Sixserver needed.
# DEV ONLY: credentials below are public defaults and must never be used anywhere real.
set -euo pipefail

EVO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$EVO_DIR/.." && pwd)"
STATE_DIR="$EVO_DIR/.dev"
SQL_DIR="$EVO_DIR/dev"

CONTAINER="evo-dev-db"
DB_NAME="evo"
DB_PORT="${DEV_DB_PORT:-33306}"
DB_PASSWORD="${DEV_DB_PASSWORD:-devroot}"
BACKEND_PORT="${DEV_BACKEND_PORT:-8090}"
FRONTEND_PORT="${DEV_FRONTEND_PORT:-5173}"
LINKER_SECS="${DEV_LINKER_SECS:-5}"
DEV_PASSWORD="${DEV_PASSWORD:-devpass1234}"

ADMIN_NAME="devadmin"
PLAYERS=(cr7 messi ronaldinho zidane maradona pele cruyff xavi)
API="http://127.0.0.1:${BACKEND_PORT}/api"
WEB="http://127.0.0.1:${FRONTEND_PORT}"

usage() {
  cat <<EOF
Usage: $(basename "$0") <command> [args]

Commands:
  up                          Start DB, backend, seed, frontend (idempotent)
  seed                        Register dev players via the API and load SQL seed (backend must be up)
  sim-match <A> <B> <sa> <sb> Insert a finished 1v1 six match now (A home, B away) for the linker
  set-online <n>              Set the online-players counter (six_stats.onlineUsers) as Sixserver would
  tournament-demo             Create "Demo Cup" (2 groups, 2 qualifiers, 1 leg) with the 8 players and draw it
  status                      Show what is running and the URLs
  logs [backend|frontend|db]  Tail a log (default: backend)
  down [--keep-db]            Stop backend and frontend and remove the DB container
  reset                       down + remove DB, then up
  help                        This text

Environment (defaults):
  DEV_DB_PORT=33306  DEV_DB_PASSWORD=devroot  DEV_BACKEND_PORT=8090  DEV_FRONTEND_PORT=5173
  DEV_LINKER_SECS=5  DEV_PASSWORD=devpass1234 (password of every seeded player)
Note: the Vite proxy in frontend/vite.config.ts targets localhost:8090, so keep DEV_BACKEND_PORT=8090
for the UI to work.

Players: ${ADMIN_NAME} (admin), ${PLAYERS[*]}
State (pids, logs): ${STATE_DIR}
EOF
}

die() { echo "error: $*" >&2; exit 1; }
info() { echo "==> $*"; }

need() {
  local c
  for c in "$@"; do
    command -v "$c" >/dev/null 2>&1 || die "'$c' is required but not installed"
  done
}

db_exec() {
  docker exec -i -e MYSQL_PWD="$DB_PASSWORD" "$CONTAINER" \
    mysql -h127.0.0.1 -uroot --default-character-set=utf8 "$@"
}

container_exists() { docker ps -a --format '{{.Names}}' | grep -qx "$CONTAINER"; }
container_running() { docker ps --format '{{.Names}}' | grep -qx "$CONTAINER"; }

pid_alive() {
  local f="$STATE_DIR/$1.pid"
  [[ -f "$f" ]] || return 1
  local pid
  pid="$(cat "$f")"
  [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null
}

backend_healthy() {
  curl -fsS --max-time 2 "$API/health" 2>/dev/null | grep -q '"ok"'
}

frontend_up() {
  curl -fsS --max-time 2 -o /dev/null "$WEB/" 2>/dev/null
}

wait_for() { # <label> <timeout_secs> <command...>
  local label="$1" timeout="$2" i=0
  shift 2
  until "$@"; do
    i=$((i + 1))
    if ((i > timeout)); then die "timed out waiting for $label (see logs: $(basename "$0") logs)"; fi
    sleep 1
  done
}

stop_group() { # <name>
  local f="$STATE_DIR/$1.pid" pid i
  [[ -f "$f" ]] || return 0
  pid="$(cat "$f")"
  if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
    # The service was started with setsid, so its pid is also the process group id.
    kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
    for i in $(seq 1 20); do
      kill -0 "$pid" 2>/dev/null || break
      sleep 0.5
      if ((i == 20)); then kill -KILL -- "-$pid" 2>/dev/null || true; fi
    done
  fi
  rm -f "$f"
}

start_db() {
  need docker
  if container_running; then
    info "db container already running"
  elif container_exists; then
    info "starting existing db container"
    docker start "$CONTAINER" >/dev/null
  else
    info "creating MySQL 5.7 container $CONTAINER on port $DB_PORT"
    docker run -d --name "$CONTAINER" \
      -e MYSQL_ROOT_PASSWORD="$DB_PASSWORD" -e MYSQL_DATABASE="$DB_NAME" \
      -p "127.0.0.1:${DB_PORT}:3306" \
      -v "$REPO_DIR/setup:/docker-entrypoint-initdb.d:ro" \
      mysql:5.7 >/dev/null
  fi
  info "waiting for MySQL (TCP, schema loaded)"
  # The image restarts mysqld during init, so probe over TCP for a table dbinit.sql creates.
  db_ready() { db_exec -N -e "SELECT COUNT(*) FROM $DB_NAME.weblm_admin" >/dev/null 2>&1; }
  wait_for "MySQL" 180 db_ready
}

start_backend() {
  need cargo curl
  if backend_healthy; then
    info "backend already healthy"
    return 0
  fi
  if pid_alive backend; then
    info "backend process exists but is not healthy yet, waiting"
  else
    info "starting backend (first build can take minutes)"
    mkdir -p "$STATE_DIR"
    DATABASE_URL="mysql://root:${DB_PASSWORD}@127.0.0.1:${DB_PORT}/${DB_NAME}" \
      COOKIE_SECURE=false \
      LINKER_INTERVAL_SECS="$LINKER_SECS" \
      BIND_ADDR="127.0.0.1:${BACKEND_PORT}" \
      setsid cargo run --manifest-path "$EVO_DIR/backend/Cargo.toml" \
      >"$STATE_DIR/backend.log" 2>&1 &
    echo "$!" >"$STATE_DIR/backend.pid"
  fi
  backend_ready() {
    pid_alive backend || die "backend exited, see $STATE_DIR/backend.log"
    backend_healthy
  }
  wait_for "backend /api/health" 900 backend_ready
}

start_frontend() {
  need node npm curl
  if frontend_up; then
    info "frontend already serving on $WEB"
    return 0
  fi
  if ! pid_alive frontend; then
    mkdir -p "$STATE_DIR"
    if [[ ! -d "$EVO_DIR/frontend/node_modules" ]]; then
      info "installing frontend dependencies (npm ci --ignore-scripts)"
      (cd "$EVO_DIR/frontend" && npm ci --ignore-scripts >"$STATE_DIR/npm-install.log" 2>&1) ||
        die "npm ci failed, see $STATE_DIR/npm-install.log"
    fi
    info "starting Vite dev server"
    setsid bash -c 'cd "$1" && shift && exec npm run dev -- "$@"' _ "$EVO_DIR/frontend" \
      --host 127.0.0.1 --port "$FRONTEND_PORT" --strictPort \
      >"$STATE_DIR/frontend.log" 2>&1 &
    echo "$!" >"$STATE_DIR/frontend.pid"
  fi
  frontend_ready() {
    pid_alive frontend || die "frontend exited, see $STATE_DIR/frontend.log"
    frontend_up
  }
  wait_for "frontend" 120 frontend_ready
}

register_player() { # <name>
  local name="$1" idx="$2" code serial
  serial="$(printf 'DEVSERIAL0000000%04d' "$idx")"
  code="$(curl -sS -o /dev/null -w '%{http_code}' -X POST "$API/auth/register" \
    -H 'Content-Type: application/json' \
    -d "$(jq -n --arg n "$name" --arg p "$DEV_PASSWORD" --arg s "$serial" \
      '{name:$n,password:$p,serial:$s}')")"
  case "$code" in
    201) echo "  registered $name" ;;
    409) echo "  $name already exists" ;;
    *) die "register $name failed with HTTP $code" ;;
  esac
}

cmd_seed() {
  need docker curl jq
  container_running || die "db container is not running (run: $(basename "$0") up)"
  backend_healthy || die "backend is not healthy at $API (run: $(basename "$0") up)"
  info "registering players through the API"
  register_player "$ADMIN_NAME" 0
  local i=1 p
  for p in "${PLAYERS[@]}"; do
    register_player "$p" "$i"
    i=$((i + 1))
  done
  info "loading SQL seed (admin flag, profiles, historical matches)"
  db_exec "$DB_NAME" <"$SQL_DIR/seed.sql"
  echo "  profiles: $(db_exec -N "$DB_NAME" -e 'SELECT COUNT(*) FROM six_profiles')," \
    "seed matches: $(db_exec -N "$DB_NAME" -e "SELECT COUNT(*) FROM six_matches WHERE lobbyName='dev-seed'")"
}

cmd_up() {
  start_db
  start_backend
  cmd_seed
  start_frontend
  print_summary
}

print_summary() {
  cat <<EOF

evo-next dev environment is up (DEV ONLY credentials):
  App:      $WEB
  API:      $API
  Admin:    $ADMIN_NAME / $DEV_PASSWORD
  Players:  ${PLAYERS[*]} / $DEV_PASSWORD
  MySQL:    127.0.0.1:$DB_PORT db=$DB_NAME user=root (password: DEV_DB_PASSWORD, default devroot)
Next: $(basename "$0") tournament-demo ; $(basename "$0") sim-match cr7 messi 2 1
EOF
}

cmd_sim_match() {
  [[ $# -eq 4 ]] || die "usage: sim-match <playerA> <playerB> <scoreA> <scoreB>"
  need docker
  local a="$1" b="$2" sa="$3" sb="$4"
  [[ "$a" =~ ^[A-Za-z0-9_.-]{1,20}$ && "$b" =~ ^[A-Za-z0-9_.-]{1,20}$ ]] || die "invalid player name"
  [[ "$sa" =~ ^[0-9]{1,2}$ && "$sb" =~ ^[0-9]{1,2}$ ]] || die "scores must be non-negative integers (0-99)"
  [[ "$a" != "$b" ]] || die "players must differ"
  container_running || die "db container is not running (run: $(basename "$0") up)"
  local n
  for n in "$a" "$b"; do
    [[ "$(db_exec -N "$DB_NAME" -e "SELECT COUNT(*) FROM six_profiles WHERE name='$n' AND deleted=0")" -ge 1 ]] ||
      die "no six profile named '$n' (seeded: ${PLAYERS[*]})"
  done
  local id
  id="$({
    echo "SET @a='$a', @b='$b', @sa=$sa, @sb=$sb;"
    cat "$SQL_DIR/sim-match.sql"
  } | db_exec -N "$DB_NAME")"
  echo "inserted six match id $id: $a $sa - $sb $b (linker runs every ${LINKER_SECS}s)"
}

cmd_set_online() {
  [[ $# -eq 1 ]] || die "usage: set-online <n>"
  need docker
  local n="$1"
  [[ "$n" =~ ^[0-9]{1,9}$ ]] || die "n must be a non-negative integer (max 9 digits)"
  container_running || die "db container is not running (run: $(basename "$0") up)"
  # six_stats is a single-row table; insert the row if a fresh DB has none.
  db_exec "$DB_NAME" -e "UPDATE six_stats SET onlineUsers=$n; \
    INSERT INTO six_stats (onlineUsers, maintenance, season, debugMode) \
    SELECT $n, 0, 1, 0 FROM DUAL WHERE NOT EXISTS (SELECT 1 FROM six_stats)"
  echo "onlineUsers set to $(db_exec -N "$DB_NAME" -e 'SELECT onlineUsers FROM six_stats LIMIT 1') (the UI picks it up on its next poll)"
}

cmd_tournament_demo() {
  need curl jq docker
  backend_healthy || die "backend is not healthy at $API (run: $(basename "$0") up)"
  local jar existing
  jar="$(mktemp)"
  trap 'rm -f "${jar:-}"' EXIT
  curl -fsS -c "$jar" -X POST "$API/auth/login" -H 'Content-Type: application/json' \
    -d "$(jq -n --arg n "$ADMIN_NAME" --arg p "$DEV_PASSWORD" '{name:$n,password:$p}')" >/dev/null ||
    die "admin login failed (did you run seed?)"
  existing="$(curl -fsS -b "$jar" "$API/tournaments" | jq -r '[.data[]? | select(.name=="Demo Cup")][0].id // empty')"
  if [[ -n "$existing" ]]; then
    echo "Demo Cup already exists (id $existing): http://localhost:${FRONTEND_PORT}/tournaments/$existing"
    return 0
  fi
  local tid ids
  tid="$(curl -fsS -b "$jar" -X POST "$API/admin/tournaments" -H 'Content-Type: application/json' \
    -d '{"name":"Demo Cup","numGroups":2,"qualifiersPerGroup":2,"groupLegs":1}' | jq -r '.data.id')"
  [[ "$tid" =~ ^[0-9]+$ ]] || die "tournament creation failed"
  ids="$(db_exec -N "$DB_NAME" -e \
    "SELECT player_id FROM weblm_players WHERE name IN ($(printf "'%s'," "${PLAYERS[@]}" | sed 's/,$//'))" |
    jq -Rn '[inputs | tonumber]')"
  curl -fsS -b "$jar" -X PUT "$API/admin/tournaments/$tid/entries" -H 'Content-Type: application/json' \
    -d "$(jq -n --argjson ids "$ids" '{playerIds:$ids}')" >/dev/null || die "setting entries failed"
  curl -fsS -b "$jar" -X POST "$API/admin/tournaments/$tid/draw" -H 'Content-Type: application/json' \
    -d '{"mode":"random"}' >/dev/null || die "draw failed"
  echo "Demo Cup created and drawn (id $tid): http://localhost:${FRONTEND_PORT}/tournaments/$tid"
}

cmd_status() {
  need docker
  if container_running; then
    echo "db:       running ($CONTAINER, 127.0.0.1:$DB_PORT)"
  elif container_exists; then
    echo "db:       stopped ($CONTAINER)"
  else
    echo "db:       not created"
  fi
  if pid_alive backend; then
    echo "backend:  pid $(cat "$STATE_DIR/backend.pid"), health: $(backend_healthy && echo ok || echo down) ($API)"
  else
    echo "backend:  not running"
  fi
  if pid_alive frontend; then
    echo "frontend: pid $(cat "$STATE_DIR/frontend.pid"), serving: $(frontend_up && echo yes || echo no) ($WEB)"
  else
    echo "frontend: not running"
  fi
}

cmd_logs() {
  case "${1:-backend}" in
    backend) tail -n 100 -f "$STATE_DIR/backend.log" ;;
    frontend) tail -n 100 -f "$STATE_DIR/frontend.log" ;;
    db) docker logs -f --tail 100 "$CONTAINER" ;;
    *) die "unknown log '$1' (backend|frontend|db)" ;;
  esac
}

cmd_down() {
  local keep_db=0
  [[ "${1:-}" == "--keep-db" ]] && keep_db=1
  stop_group frontend
  stop_group backend
  if ((keep_db == 0)) && command -v docker >/dev/null 2>&1 && container_exists; then
    info "removing db container"
    docker rm -f "$CONTAINER" >/dev/null
  fi
  info "stopped"
}

cmd_reset() {
  cmd_down
  cmd_up
}

main() {
  local cmd="${1:-help}"
  shift || true
  case "$cmd" in
    up) cmd_up ;;
    seed) cmd_seed ;;
    sim-match) cmd_sim_match "$@" ;;
    set-online) cmd_set_online "$@" ;;
    tournament-demo) cmd_tournament_demo ;;
    status) cmd_status ;;
    logs) cmd_logs "$@" ;;
    down) cmd_down "$@" ;;
    reset) cmd_reset ;;
    help | -h | --help) usage ;;
    *) usage >&2; exit 2 ;;
  esac
}

main "$@"
