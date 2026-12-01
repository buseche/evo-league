# Changelog

Todos los cambios relevantes de este proyecto se documentan en este archivo.

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto
usa [Versionado Semantico](https://semver.org/lang/es/).

Alcance: este changelog cubre el trabajo de este fork. El sitio PHP legacy y Sixserver
conservan su historial original en `git log`; solo se listan aqui los cambios que
`evo-next` introduce o que Sixserver necesita para integrarse con el.

## [Unreleased]

## [0.1.0] - 2026-12-01

Primera version de **evo-next**: reescritura de la web de evo-League con backend
Rust/Axum y frontend Vue 3 + AdminLTE (`evo-next/`). Convive con el sitio PHP legacy y con
Sixserver sobre la misma base de datos MySQL: `evo-next` reutiliza las tablas legacy
(`weblm_*`, `six_*`) y agrega las suyas con prefijo `evo_` mediante migraciones automaticas.

Las versiones de `evo-next/backend/Cargo.toml`, `evo-next/stun/Cargo.toml` y
`evo-next/frontend/package.json` ya estaban en 0.1.0; este release no las modifica. El tag
`v0.1.0` esta pendiente de crearse.

### Base

- Soporte Docker para despliegue local y VPS (`docker-compose.yaml`,
  `docker-compose.vps.yaml`, `docker/`, `Sixserver/Dockerfile`), aportado por el PR #22 al
  repositorio original de IkeC. Es la linea base sobre la que se construye este release.

### Added

#### Responder STUN propio (`evo-next/stun`)

- Servicio `evo-stun` en Rust que imita a `stun.pes6.es` (RFC 3489) para que el cliente de
  PES6 descubra su ip:puerto UDP publico. Escucha en UDP 3478 y 3479 (`STUN_PORTS`) y
  requiere `STUN_PUBLIC_IP`.
- Servicio `evo-stun` en ambos archivos compose.

#### Autenticacion con compatibilidad hash6

- Registro, login, logout y cambio de contrasena contra la tabla legacy `weblm_players`.
  El registro calcula el `hash6` de Sixserver a partir de serial, usuario y contrasena, de
  modo que la cuenta web y la cuenta del juego son la misma.
- Sesiones por cookie `evo_session` (`HttpOnly`, `SameSite=Strict`); en base de datos solo se
  guarda el digest del token. Tabla `evo_sessions`.
- Rol de administrador verificado contra la tabla legacy `weblm_admin`
  (`admin_full = 'yes'`).
- Limitador de intentos fallidos de login en memoria.
- Aprobacion de cuentas configurable (`AUTO_APPROVE`) y rechazo de cuentas baneadas.

#### Area del jugador

- Perfil, resumen y historial de partidos con paginacion por cursor
  (`/api/me/...`).

#### Torneos

- Torneos con fase de grupos y eliminatoria, con motor de sorteo y clasificacion puro
  (sin I/O) cubierto por tests.
- Resultados manuales desde el panel de administracion y automaticos: un proceso
  periodico (`LINKER_INTERVAL_SECS`, 60 s por defecto) enlaza los partidos 1v1 terminados
  en Sixserver con los partidos pendientes del torneo.
- Tablas `evo_tournaments` y relacionadas (migracion `0002_evo_tournaments.sql`).

#### Importacion de parches

- Parser nativo de option files de PES6 (`KONAMI-WIN32PES6OPT`), con verificacion de
  tamano y de checksum por bloque.
- Importacion alternativa por CSV y JSON, vista previa antes de importar, renombrado de
  equipos y asignacion de equipos del parche a las inscripciones de cada torneo.
- Tablas `evo_patches` y relacionadas (migracion `0003_evo_patches.sql`).
- Limitaciones conocidas:
  - Los nombres de selecciones nacionales salen de las ranuras originales del juego, y los
    parches las reutilizan: una "seleccion" puede aparecer con el nombre original aunque el
    parche la use para otra cosa. Se corrige renombrando.
  - El mapeo de ids de clubes (`73 + ranura`) es una suposicion **no verificada** contra
    trafico real de Sixserver (`CLUB_TEAM_BASE` en
    `evo-next/backend/src/patches/option_file/layout.rs`).

#### Jugadores en linea

- Contador de jugadores conectados leido de `six_stats.onlineUsers`. Es aproximado: Sixserver
  lo actualiza cada ~60 s y el dato no incluye marca de tiempo.

#### Lobbies gestionados desde la web

- Tablas `evo_lobbies` (lista deseada) y `evo_lobbies_active` (lo que corre realmente)
  (migracion `0004_evo_lobbies.sql`).
- Sixserver lee los lobbies de la base de datos al arrancar
  (`Sixserver/lib/fiveserver/lobbies_db.py`) y usa la lista de `sixserver.yaml` como
  respaldo cuando la tabla esta vacia o no existe.
- Reinicio controlado desde el panel: `evo-next` llama a `POST /restart` de la API de
  administracion de Sixserver y Docker (`restart: unless-stopped`) levanta el proceso de
  nuevo con los lobbies guardados. Desconecta a todos los jugadores; el panel muestra
  cuantos estaban en linea. Variables `SIXSERVER_ADMIN_URL`, `SIXSERVER_ADMIN_USER`,
  `SIXSERVER_ADMIN_PASSWORD` y `SIXSERVER_ADMIN_TLS_INSECURE`.

#### Branding

- Creditos en el pie de pagina a IkeC (autor original de evo-League y Sixserver) y a
  Bucketcode.
- Nombre del sitio y logo administrables desde el panel. Solo se aceptan PNG, JPEG, GIF y
  WebP, hasta 1 MB; el logo se guarda en la base de datos (tabla `evo_branding`,
  migracion `0005_evo_branding.sql`).

#### Herramientas de desarrollo

- `evo-next/dev.sh`: levanta MySQL 5.7 en Docker, backend y Vite con datos de prueba
  (`up`, `seed`, `sim-match`, `set-online`, `tournament-demo`, `status`, `logs`, `down`,
  `reset`). Ver `evo-next/DEV.md`.

#### Documentacion

- Wiki en Markdown en `evo-next/docs/` (arquitectura, despliegue en VPS, configuracion,
  operacion, guia de administracion y solucion de problemas).

### Changed

- Sixserver incorpora `lobbies_db.py`, un recurso `/restart` en su API de administracion y
  la carga de lobbies desde la base de datos; el comportamiento con `sixserver.yaml` sin
  tabla `evo_lobbies` no cambia.
- `docker-compose.yaml` y `docker-compose.vps.yaml` suman los servicios `evo-stun` y
  `evo-next`. En el compose VPS, `evo-next` solo se publica en `127.0.0.1:8083`.

### Fixed

- Las contrasenas cortas se aceptan en el registro web: la contrasena web es la misma que se
  escribe en PES6 como `Usuario-Contrasena` y el sitio legacy no imponia minimo (solo se
  rechaza la vacia; maximo 72 bytes por el limite de bcrypt).

### Security

- Los logos SVG se rechazan; las subidas del logo se validan por magic bytes, no por la
  extension ni por el `Content-Type` declarado.
- Los option files subidos se validan (tamano y checksum) antes de procesarse; la subida
  esta limitada a 5 MB.
- La contrasena de la API de administracion de Sixserver no aparece en logs
  (formato `Debug` redactado).
- Sin `SIXSERVER_ADMIN_URL`, `SIXSERVER_ADMIN_USER` y `SIXSERVER_ADMIN_PASSWORD` los tres
  definidos, el reinicio desde la web queda deshabilitado (501) en lugar de enviar
  peticiones incompletas.

#### Notas de seguridad para quien despliega

- `Sixserver/etc/conf/admin6.yaml` trae `AdminPassword: yourpassword` como marcador. **Debe
  cambiarse** antes de exponer o usar el servicio.
- La clave TLS autofirmada incluida en `Sixserver/etc/keys` es publica (esta en el
  repositorio) y esta expirada. El TLS hacia la API de administracion solo es aceptable
  dentro de la red privada de compose; para eso existe `SIXSERVER_ADMIN_TLS_INSECURE=true`.
  No usar esa clave para nada expuesto a Internet.
- No publicar el puerto 8191 (API de administracion de Sixserver) ni el de la base de
  datos. En el compose VPS ninguno se publica.
- El compose VPS trae contrasenas de base de datos de ejemplo (`CHANGE_THIS_ROOT_PASS`,
  `LATAMeSportsPES6`) que deben sustituirse por valores propios.

[Unreleased]: https://github.com/buseche/evo-league/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/buseche/evo-league/releases/tag/v0.1.0
