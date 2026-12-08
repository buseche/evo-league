# Changelog

Todos los cambios relevantes de este proyecto se documentan en este archivo.

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto
usa [Versionado Semantico](https://semver.org/lang/es/).

Alcance: este changelog cubre el trabajo de este fork. El sitio PHP legacy y Sixserver
conservan su historial original en `git log`; solo se listan aqui los cambios que
`evo-next` introduce o que Sixserver necesita para integrarse con el.

## [Unreleased]

Nota: como el tag `v0.1.0` aun no se ha creado, los mantenedores pueden incorporar esta seccion
a `0.1.0` antes de etiquetar.

### Added

- Serial del juego editable por el propietario: `PUT /api/me/serial` con `{ "serial", "password" }`
  agrega o reemplaza `serial6` y recalcula `hash6` (que mezcla serial, nombre y contrasena, por eso
  exige la contrasena actual: 403 si no coincide, con el mismo limitador de intentos que el cambio
  de contrasena; 422 si el serial es invalido; 409 si ese `hash6` ya pertenece a otro jugador).
  `OwnerProfile` (solo `GET|PUT /api/me/profile`) suma `serial` (`XXXX-XXXX-XXXX-XXXX-XXXX`, `null` si
  no hay): el propietario ve su propio serial; `PublicProfile` y las respuestas a otros miembros
  nunca lo incluyen. El perfil propio del frontend muestra el serial y la seccion "Serial del juego".
- Eliminatoria directa en la API de `evo-next` (migracion `0010`): `groupStage: false` al crear el
  torneo omite la fase de grupos; `POST .../draw` asigna la siembra (`random` o `seeded`) y
  construye el cuadro de 2 a 64 inscripciones, con byes para los mejores sembrados, ida y vuelta,
  tercer puesto y las mismas reglas de global y penales. `advance` responde 409 en estos torneos.
  `TournamentView` suma `groupStage` (los torneos existentes y las altas sin el campo siguen con
  grupos).
- Perfil de jugador en la API de `evo-next` (migracion `0009`). `GET /api/players/{id}` exige sesion (cualquier miembro autenticado; 401 sin ella) y
  expone solo el nombre de usuario y estadisticas (perfiles Sixserver con puntos, rating, W/D/L,
  % de victorias y % de DC de temporada y totales, y el registro de torneos). Los datos personales
  (alias, nacionalidad, pais, mensaje, equipos favoritos, avatar), los trofeos (medallas de
  temporada, titulos de torneo, premios) y la sancion activa solo los devuelven las rutas del
  propietario: `GET|PUT /api/me/profile` y `GET|PUT|DELETE /api/me/avatar` (PNG/JPEG/GIF detectados
  por bytes, maximo 512 KB, con ETag). Alias, mensaje, nacionalidad y pais se guardan en
  `weblm_players` para que el sitio legacy siga coherente. `GET /api/countries` lista los valores
  validos.
  `PUT /api/me/profile` reemplaza todos los campos (los omitidos se vacian) y rechaza claves
  desconocidas; alias y mensaje rechazan `< > & " ' \``, caracteres fuera del BMP (emoji) y
  caracteres de formato/bidi, porque el sitio legacy los imprime sin escapar y `weblm_players`
  es utf8 de 3 bytes.
  `GET /api/teams` (solo requiere sesion, sin permisos; `/api/countries` sigue siendo anonimo porque es una lista estatica) lista los equipos elegibles como favoritos
  (`index`, `name`, `abbr`; un registro por indice, con el nombre del parche mas reciente).
- Perfil de jugador en el frontend de `evo-next`. `/players/:id` muestra solo el nombre y las
  estadisticas del endpoint (solo miembros autenticados), y los nombres de jugador de clasificaciones, calendario y
  cuadro de los torneos enlazan a esa pagina. `/me/profile` (entrada de menu "Mi perfil") permite
  editar alias, mensaje, nacionalidad, pais y equipos favoritos con la misma validacion que el
  backend, subir, reemplazar o eliminar el avatar (PNG/JPEG/GIF, maximo 512 KB) y muestra los
  trofeos y la sancion activa. Los equipos favoritos se eligen con `GET /api/teams`, disponible para
  cualquier miembro.
- Formatos de torneo configurables en la API de `evo-next` (migracion `0008`): una liga o grupos
  como fase 1 y una fase final opcional (`finalFormat`: `none`, `knockout` o `league`), eliminatoria
  a ida y vuelta (`knockoutLegs`, `finalLegs`), partido por el tercer puesto (`thirdPlace`) y liguilla
  final (`finalLeagueLegs`). Los cruces a doble partido se deciden por marcador global y, si queda
  igualado, por penales (sin regla de gol de visitante). Nuevo `POST .../advance`; `POST .../knockout`
  sigue funcionando como alias. El detalle del torneo suma `finalStandings`, `ties`, `thirdPlace`
  y `podium`, y cada partido suma `leg`. Los torneos existentes quedan como eliminatoria a partido unico.
- SweetAlert2 en el frontend de `evo-next` (tema por defecto): las confirmaciones destructivas
  (eliminar torneo borrador, lobby o parche, quitar el logo, desbanear) usan un dialogo en lugar de
  `window.confirm`, y las acciones de administracion que antes solo cambiaban la pantalla muestran
  un aviso breve (toast) al completarse. Los errores de validacion y del servidor siguen siendo
  alertas en linea y los modales propios no cambian.
- Roles y permisos en `evo-next`. Ocho permisos (`tournaments.manage`, `patches.manage`,
  `lobbies.manage`, `server.restart`, `branding.manage`, `players.approve`, `players.ban`,
  `roles.manage`) y tres roles fijos definidos en codigo: `admin` (todos los permisos),
  `moderator` (`players.approve`, `players.ban`) y `organizer` (`tournaments.manage`,
  `patches.manage`). Las asignaciones se guardan en `evo_user_roles` (migracion
  `0006_evo_roles.sql`) y un administrador las gestiona en la pantalla `/admin/roles`; nadie puede
  cambiar sus propios roles ni quitar al ultimo administrador.
- Las banderas legacy de `weblm_admin` se respetan en solo lectura: `admin_full = 'yes'`
  equivale al rol `admin`, `mod_full = 'yes'` al rol `moderator` y `admin_ban = 'yes'` concede
  solo `players.ban` (no es un rol).
- Gestion de miembros en `/admin/members` (`/api/admin/members`). Estados: pendiente, activo,
  baneado y rechazado. Acciones: aprobar, rechazar con motivo, banear (motivo, duracion
  opcional en dias y enlace opcional al foro), desbanear, advertir e historial de sanciones.
- Registro de auditoria (`evo_audit_log`) y pantalla `/admin/audit` (`GET /api/admin/audit`)
  con asignaciones de roles, acciones sobre miembros, expiraciones de baneo y reinicios del
  servidor de juego.
- Tarea automatica de expiracion de baneos y advertencias temporales, configurable con
  `BAN_EXPIRY_INTERVAL_SECS` (300 s por defecto; `0` la desactiva).
- Asistente de configuracion inicial en `evo-next` (`/setup`, migracion `0007_evo_setup.sql`,
  tabla `evo_setup`). Cuando no hay un administrador real, `evo-next` genera al arrancar un
  token de un solo uso y lo escribe en su log (`SETUP TOKEN: XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX`);
  el asistente pide el token, ejecuta 9 comprobaciones (`database`, `schema`, `migrations`,
  `sixserver_stats`, `sixserver_running`, `sixserver_admin`, `sixserver_admin_password`,
  `default_admin`, `cookies`; solo las tres primeras bloquean) y crea el superadministrador
  (rol `admin` explicito en `evo_user_roles`, serial de PES6 opcional). Al terminar inicia la
  sesion, desactiva la cuenta de fabrica `Admin` solo si conserva `changeme` y registra
  `setup.complete` y `setup.default_admin_disabled` en la auditoria. Endpoints publicos:
  `GET /api/setup/status`, `POST /api/setup/verify`, `GET /api/setup/checks` y
  `POST /api/setup/complete`. Los despliegues que ya tienen otro administrador real no ven el
  asistente.
- Banner de seguridad en el panel de administracion (`GET /api/admin/security`,
  `POST /api/admin/security/disable-default-admin`, permiso `roles.manage`): avisa si la cuenta
  `Admin` sigue con `changeme` (con boton "Desactivar cuenta Admin", que se niega si no quedaria
  otro administrador; registra `security.default_admin_disabled`) y si la contrasena de
  administracion de Sixserver es de ejemplo.

### Changed

- `docker-compose.vps.yaml` es independiente de la ruta del clon: todos los contextos de
  construccion y montajes son relativos al archivo (`./Sixserver`, `./evo-next`,
  `./evo-next/stun`, `./docker`, `./http`, `./cron`, `./setup`). Desaparecen las rutas
  absolutas del servidor original.
- Toda la configuracion especifica del entorno sale de un `.env` junto al compose (plantilla
  versionada en `.env.example`): contrasenas y nombre de MySQL, credenciales de administracion
  de Sixserver, IP publica, puertos del host, `COOKIE_SECURE`, bind de `evo-next`, `TZ` y
  `COMPOSE_PROJECT_NAME`. `EVO_NEXT_DATABASE_URL` pasa a ser opcional (se construye con
  `MYSQL_*`).
- `db` monta `./setup` en `/docker-entrypoint-initdb.d` (solo lectura): un volumen nuevo carga
  `setup/dbinit.sql` solo; una base ya creada no se toca. Su `healthcheck` ya no lleva la
  contrasena escrita.
- La web PHP legacy deja de exponerse: sin puerto publicado ni montaje de `htdocs` del host.
  El servicio `web` queda como ejecutor interno de los cron que Sixserver necesita; el sitio
  (`http/`) y los scripts (`cron/`) se copian a la imagen al construirla (contextos
  adicionales `site` y `cron`; `docker/Dockerfile.web` conserva el comportamiento anterior
  sin ellos). Tiene `healthcheck` (demonio `cron`).
- phpMyAdmin pasa al perfil opcional `tools` (no arranca por defecto), enlazado a
  `127.0.0.1:8082` por defecto.
- Sixserver se configura desde el entorno en el VPS: el compose ya no monta
  `Sixserver/etc/conf`. Nuevas variables `EVO_DB_HOST`, `EVO_DB_PORT`, `EVO_DB_NAME`,
  `EVO_DB_USER`, `EVO_DB_PASSWORD`, `EVO_SERVER_IP`, `EVO_ADMIN_USER` y `EVO_ADMIN_PASSWORD`
  sobrescriben los YAML (`Sixserver/lib/fiveserver/envconfig.py`, con pruebas unitarias).
  Sin variables el comportamiento es identico al anterior.
- `http/config.php` y `cron/maintenance.sh` leen `EVO_DB_HOST`, `EVO_DB_NAME`, `EVO_DB_USER` y
  `EVO_DB_PASSWORD` (por defecto los valores de siempre, asi `docker-compose.yaml` local
  sigue igual). En el VPS los cron usan el usuario de aplicacion en lugar de `root`.
- Los servicios del compose VPS ya no tienen `container_name`: usa `docker compose exec|logs
  <servicio>`. La documentacion de `evo-next/docs/` se actualizo en consecuencia.
- Documentacion de despliegue, configuracion, operacion y resolucion de problemas actualizada
  al flujo `.env`, con notas para actualizar un despliegue existente (base y usuario `pes6`,
  volumen previo, `COMPOSE_PROJECT_NAME`).
- Todos los endpoints `/api/admin/*` exigen su permiso especifico en lugar de una unica
  comprobacion de administrador; sin el permiso responden 403 `missing permission <clave>`.
  `GET /api/auth/me` y el login devuelven `roles` y `permissions`.
- Mensajes del login segun el motivo: `account is banned`, `registration rejected: <motivo>`
  (o `registration rejected` sin motivo) y `account pending approval`.
- El menu lateral muestra cada entrada de administracion segun el permiso; la entrada
  "Administracion" pasa a llamarse "Gestionar torneos".
- La guia de despliegue (`evo-next/docs/deploy-vps.md`) usa el asistente de configuracion como
  via principal para crear el primer administrador; el procedimiento SQL con `weblm_admin` pasa
  a ser solo de recuperacion de acceso. La documentacion de administracion, operacion,
  configuracion y solucion de problemas se actualizo en consecuencia (no hay variables de
  entorno para el primer administrador).

### Fixed

- Los scripts de `cron/` fallaban en el contenedor `web` con `Failed opening required
  '/config.php'` porque, bajo CLI, `DOCUMENT_ROOT` esta vacio: `docker/cli-docroot.php`
  (cargado con `auto_prepend_file`) lo define sin tocar el sitio. El daemon cron tampoco
  heredaba el entorno del contenedor; el entrypoint lo vuelca a un archivo que carga el
  crontab (`BASH_ENV`).
- Los baneos temporales del sistema legacy nunca vencian en Docker porque `cron/runDaily.php`
  no esta en `docker/crontab`; ahora los cierra la tarea de expiracion de `evo-next`.

### Security

- **Cuenta `Admin` con contrasena por defecto.** `setup/dbinit.sql` inserta la cuenta `Admin`
  (player 1, aprobada, `admin_full = 'yes'`) con la contrasena publica `changeme`; antes de este
  cambio, en una instalacion nueva cualquiera podia iniciar sesion como administrador
  (verificado). Mitigacion: el asistente de configuracion desactiva esa cuenta al crear el
  superadministrador (solo si conserva `changeme`) y, en despliegues existentes con otro
  administrador, el banner de seguridad ofrece desactivarla. Quien ya tenga un despliegue creado
  desde ese volcado debe iniciar sesion y usar el boton, o ejecutar
  `UPDATE weblm_players SET approved='no' WHERE player_id=1 AND name='Admin';` tras comprobar
  que existe otro administrador.
- El token del asistente se genera con el CSPRNG del sistema (150 bits), vive solo en memoria,
  no se guarda ni lo devuelve ninguna API y solo se escribe en el log del arranque; se compara en
  tiempo constante. Las comprobaciones, la verificacion y la finalizacion comparten el limitador
  del login (10 fallos por IP en 15 minutos, 429). Los endpoints `verify`, `checks` y `complete`
  responden 404 en cuanto el asistente termina. La finalizacion se serializa con un bloqueo de
  MySQL (`GET_LOCK`) para que una carrera produzca un solo administrador.
- Ya no hay secretos ni valores especificos del entorno en el compose VPS ni en YAML
  versionados que deban editarse en el servidor: las contrasenas de MySQL y de la API de
  administracion de Sixserver son obligatorias y sin valor por defecto
  (`${VAR:?mensaje}`). Los valores `CHANGE_THIS_ROOT_PASS`, `LATAMeSportsPES6` y
  `yourpassword` dejan de usarse en el VPS.
- La web legacy ya no es alcanzable desde el exterior ni desde loopback; 8191 y MySQL siguen
  sin publicarse.
- Sixserver no escribe los valores sobrescritos desde el entorno de vuelta a su YAML ni los
  registra (solo los nombres de las claves).
- Un baneo pone `approved = 'no'` en `weblm_players`, que es lo que Sixserver comprueba al
  iniciar sesion, y borra las sesiones web del jugador.
- Un moderador no puede actuar sobre un miembro con permisos que el no tiene (por ejemplo un
  administrador) ni sobre si mismo.
- Los motivos y el enlace del foro (que se guardan en tablas legacy) rechazan caracteres de
  4 bytes (por ejemplo emojis), porque esas tablas son `utf8` de 3 bytes
  y la insercion fallaria con un 500.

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
