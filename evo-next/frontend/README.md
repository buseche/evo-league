# evo-next frontend

Vue 3 + TypeScript SPA (Vite, Pinia, Vue Router) styled with the AdminLTE 3 CSS theme.
Only AdminLTE's CSS is used; the sidebar toggle is reimplemented in `src/composables/usePushMenu.ts` (no jQuery).

## Scripts

- `npm run dev` - dev server; `/api` is proxied to `http://localhost:8090` (the Rust backend).
- `npm run build` - type-check, then build to `dist/`.
- `npm run typecheck`, `npm run lint`, `npm test`.

## Layout

- `src/api` - typed fetch client (success envelope `{ok,data}`, RFC 7807 errors as `ApiError`).
- `src/stores` - Pinia stores (`auth`).
- `src/router` - routes and guards (auth, admin, guest-only).
- `src/layouts`, `src/views`, `src/components`, `src/utils`, `tests`.

Note: install with `npm ci --ignore-scripts`; admin-lte's `postinstall` runs husky, which is not needed here.
