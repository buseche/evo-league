# Referencia de configuracion

## evo-next (backend)

Fuente: `evo-next/backend/src/config.rs`. El proceso falla al arrancar si falta
`DATABASE_URL` o si un valor no se puede interpretar (el mensaje nombra la variable).

| Variable | Obligatoria | Por defecto | Descripcion |
|---|---|---|---|
| `DATABASE_URL` | Si | (ninguno) | URL MySQL, por ejemplo `mysql://evo:<pass>@db:3306/evo`. Vacia equivale a ausente. En el compose VPS es `EVO_NEXT_DATABASE_URL` si esta definida y, si no, `mysql://<MYSQL_USER>:<MYSQL_PASSWORD>@db:3306/<MYSQL_DATABASE>`; la contrasena debe ser apta para una URL (hexadecimal, `openssl rand -hex 24`), el backend no acepta variables sueltas. |
| `BIND_ADDR` | No | `0.0.0.0:8090` | Direccion y puerto de escucha dentro del contenedor. El compose publica `127.0.0.1:8083 -> 8090`. |
| `STATIC_DIR` | No | `./static` | Directorio de la SPA compilada. La imagen lo fija en `/app/static`. |
| `SESSION_TTL_HOURS` | No | `168` | Duracion de la sesion en horas (7 dias). |
| `AUTO_APPROVE` | No | `true` | Si es `true`, las cuentas nuevas quedan aprobadas y con sesion iniciada. Con `false` quedan pendientes (`approved = 'no'`) y el login responde 403 "account pending approval". La aprobacion se hace desde Miembros (`/admin/members`, permiso `players.approve`; ver [admin-guide.md](admin-guide.md#miembros)). |
| `COOKIE_SECURE` | No | `true` | Marca la cookie `evo_session` como `Secure`. Poner `false` solo para pruebas por HTTP plano; detras de HTTPS dejar `true`. |
| `LINKER_INTERVAL_SECS` | No | `60` | Cada cuantos segundos se enlazan los partidos 1v1 terminados de Sixserver con los partidos pendientes de torneos. |
| `BAN_EXPIRY_INTERVAL_SECS` | No | `300` | Cada cuantos segundos la tarea de expiracion cierra los baneos y advertencias temporales vencidos y restaura a los jugadores baneados (`approved = 'yes'`). `0` desactiva la tarea; un valor no numerico o negativo impide arrancar. `docker-compose.vps.yaml` la reenvia al contenedor: se configura desde `.env` (por defecto `300`) y hay que recrear el servicio (`up -d evo-next`) tras cambiarla. Detalle en [operations.md](operations.md#expiracion-de-baneos). |
| `SIXSERVER_ADMIN_URL` | No | vacio | URL base de la API de administracion de Sixserver; debe empezar por `http://` o `https://` (si no, falla el arranque). Ejemplo: `https://sixserver:8191`. |
| `SIXSERVER_ADMIN_USER` | No | vacio | `AdminUser` de la API de Sixserver (en el VPS, el mismo `SIXSERVER_ADMIN_USER` que recibe Sixserver como `EVO_ADMIN_USER`). |
| `SIXSERVER_ADMIN_PASSWORD` | No | vacio | `AdminPassword` de la API de Sixserver (`SIXSERVER_ADMIN_PASSWORD` en el VPS). No se recorta y nunca se escribe en logs. |
| `SIXSERVER_ADMIN_TLS_INSECURE` | No | `false` | `true` acepta el certificado autofirmado de Sixserver. Solo se evalua si las tres variables anteriores estan definidas. Valores admitidos: `true` / `false`. |
| `RUST_LOG` | No | `info,tower_http=info` | Filtro de logs (`tracing`). |

Reglas de las variables `SIXSERVER_ADMIN_*`:

- Las tres (`URL`, `USER`, `PASSWORD`) deben estar definidas y no vacias a la vez. Si falta
  alguna, el reinicio desde el panel queda **deshabilitado**: `POST /api/admin/server/restart`
  responde 501 "restart is not configured". No es un error de arranque. En el compose VPS las credenciales
  son obligatorias (una variable obligatoria sin valor impide arrancar a compose), asi que el
  reinicio queda habilitado.
- El cliente no sigue redirecciones, no usa proxies y tiene timeouts de 3 s (conexion) y 5 s
  (total).

### Primer administrador y asistente de configuracion

**No hay variables de entorno para el primer administrador**: ni usuario, ni contrasena, ni
token. El superadministrador se crea desde el asistente `/setup` (ver
[deploy-vps.md](deploy-vps.md#10-primera-cuenta-de-administrador-asistente-de-configuracion)) y
el token de un solo uso se genera en memoria y se escribe solo en el log al arrancar.

Las comprobaciones del asistente que leen configuracion (el resto consulta la base de datos):

| Comprobacion | Variables que lee |
|---|---|
| `cookies` | `COOKIE_SECURE` (se compara con la cabecera `X-Forwarded-Proto` de la peticion) |
| `sixserver_admin` | `SIXSERVER_ADMIN_URL`, `SIXSERVER_ADMIN_USER`, `SIXSERVER_ADMIN_PASSWORD`, `SIXSERVER_ADMIN_TLS_INSECURE` (sondea la API de administracion) |
| `sixserver_admin_password` | `SIXSERVER_ADMIN_PASSWORD` (aviso si es `yourpassword`, `CHANGE_ME`, `changeme`, `password` o tiene menos de 12 caracteres) |

El banner de seguridad del panel reutiliza la misma regla de contrasena debil de
`SIXSERVER_ADMIN_PASSWORD` (ver [admin-guide.md](admin-guide.md#panel-de-seguridad)).

### Compose local vs. VPS

| Aspecto | `docker-compose.yaml` (local) | `docker-compose.vps.yaml` (VPS) |
|---|---|---|
| `DATABASE_URL` | fijo: `mysql://evo_user:password@db:3306/evo` | `EVO_NEXT_DATABASE_URL` o construida con `MYSQL_*` |
| `COOKIE_SECURE` | `false` fijo | `COOKIE_SECURE` del `.env` (por defecto `true`) |
| `SIXSERVER_ADMIN_*` | fijos: `https://sixserver:8191`, `admin`, `yourpassword`, TLS insecure `true` | `.env` (usuario y contrasena obligatorios; URL y TLS con valor por defecto) |
| Publicacion de `evo-next` | `8090:8090` | `EVO_NEXT_BIND` (por defecto `127.0.0.1:8083`) -> `8090` |
| Configuracion de Sixserver | monta `Sixserver/etc/conf` | imagen + variables `EVO_*` (sin montaje) |
| Web legacy | monta `./http` y `./cron`; puerto 80 | `http/` y `cron/` dentro de la imagen; sin puertos |
| Carga de `setup/dbinit.sql` | `./setup` montado (volumen vacio) | igual, montado de solo lectura |

Los valores del compose local (`password`, `yourpassword`) son **solo para desarrollo local**.

## evo-stun

Fuente: `evo-next/stun/src/main.rs` y `evo-next/stun/README.md`.

| Variable | Obligatoria | Por defecto | Descripcion |
|---|---|---|---|
| `STUN_PUBLIC_IP` | Si | (ninguno) | Direccion IPv4 publica que se anuncia en SOURCE/CHANGED-ADDRESS. Si no es IPv4 valida el proceso termina con error. |
| `STUN_PORTS` | No | `3478,3479` | Puertos UDP a escuchar, separados por coma. El compose los fija en `"3478,3479"`; si los cambias, ajusta tambien `ports:`. |
| `RUST_LOG` | No | `info` | Filtro de logs. |

## Variables de `docker-compose.vps.yaml` (`.env`)

La lista completa, con comentarios, esta en `.env.example`. Compose lee `.env` desde el
directorio del archivo compose; las obligatorias usan `${VAR:?mensaje}` y compose falla con
"required variable ... is missing a value" si faltan.

| Variable | Obligatoria | Por defecto | Pasa a |
|---|---|---|---|
| `MYSQL_ROOT_PASSWORD`, `MYSQL_DATABASE`, `MYSQL_USER`, `MYSQL_PASSWORD` | Si | - | `db` (solo al crear el volumen); ademas `MYSQL_DATABASE/USER/PASSWORD` van como `EVO_DB_*` a `sixserver` y `web`, y forman la `DATABASE_URL` de `evo-next` |
| `SIXSERVER_ADMIN_USER`, `SIXSERVER_ADMIN_PASSWORD` | Si | - | `sixserver` (`EVO_ADMIN_USER/PASSWORD`) y `evo-next` (`SIXSERVER_ADMIN_*`) |
| `STUN_PUBLIC_IP` | Si | - | `evo-stun`; tambien `sixserver` si no hay `SIXSERVER_PUBLIC_IP` |
| `SIXSERVER_PUBLIC_IP` | No | `STUN_PUBLIC_IP` | `sixserver` (`EVO_SERVER_IP`) |
| `SIXSERVER_ADMIN_URL` | No | `https://sixserver:8191` | `evo-next` |
| `SIXSERVER_ADMIN_TLS_INSECURE` | No | `true` | `evo-next` |
| `EVO_NEXT_DATABASE_URL` | No | construida con `MYSQL_*` | `evo-next` como `DATABASE_URL` |
| `COOKIE_SECURE`, `AUTO_APPROVE`, `SESSION_TTL_HOURS`, `LINKER_INTERVAL_SECS` | No | `true`, `true`, `168`, `60` | `evo-next` |
| `EVO_NEXT_BIND` | No | `127.0.0.1:8083` | publicacion de `evo-next` |
| `SIXSERVER_PORT_GAME`, `_MAIN`, `_MENU`, `_LOGIN`, `_LOGIN_WE` | No | `10881`, `20200`-`20203` | puertos del host de `sixserver` |
| `STUN_PORT_1`, `STUN_PORT_2` | No | `3478`, `3479` | puertos UDP del host de `evo-stun` |
| `PHPMYADMIN_BIND` | No | `127.0.0.1:8082` | `phpmyadmin` (perfil `tools`) |
| `TZ` | No | `UTC` | `db`, `sixserver`, `web` |
| `COMPOSE_PROJECT_NAME` | No | nombre del directorio | prefijo de red y volumenes (lo lee compose) |

## Variables `EVO_*` de Sixserver y de la web legacy

Sixserver (`Sixserver/lib/fiveserver/envconfig.py`, aplicado en `Sixserver/etc/sixserver.tac`)
sobrescribe valores de los YAML con variables de entorno. Una variable vacia o ausente no
cambia nada: sin ninguna definida, el comportamiento es exactamente el de los YAML (compose
local). Solo se registra el nombre de las claves sobrescritas, nunca los valores. Los valores
sobrescritos no se escriben de vuelta a ningun YAML si Sixserver guarda su configuracion.

| Variable | Sobrescribe | Notas |
|---|---|---|
| `EVO_DB_HOST` | `DB.readServers` y `DB.writeServers` (`[host]`) | |
| `EVO_DB_PORT` | `DB.port` | Entero 1-65535; si no, Sixserver no arranca |
| `EVO_DB_NAME`, `EVO_DB_USER`, `EVO_DB_PASSWORD` | `DB.name`, `DB.user`, `DB.password` | |
| `EVO_SERVER_IP` | `ServerIP` | Evita la deteccion automatica externa |
| `EVO_ADMIN_USER`, `EVO_ADMIN_PASSWORD` | `AdminUser`, `AdminPassword` de `admin6.yaml` | |

La web legacy (`http/config.php`) y `cron/maintenance.sh` leen `EVO_DB_HOST`, `EVO_DB_NAME`,
`EVO_DB_USER` y `EVO_DB_PASSWORD`; sin ellas usan los valores de siempre (`db`, `evo`, `root`,
`password`, los del compose local). En el VPS el compose los fija desde `MYSQL_*` (usuario de
aplicacion, no root). Los cron no heredan el entorno del contenedor: `docker/entrypoint.sh` lo
vuelca en `/usr/local/etc/evo-cron-env.sh` (modo 600) y `docker/crontab` lo carga con
`BASH_ENV`.

## Sixserver: claves YAML relevantes

### `Sixserver/etc/conf/sixserver.yaml`

| Clave | Valor en el repo | Descripcion |
|---|---|---|
| `ServerIP` | `auto` | IP que Sixserver anuncia a los clientes. `auto` consulta `IpDetectUri`; en el VPS se fija con `EVO_SERVER_IP` (`SIXSERVER_PUBLIC_IP`). |
| `IpDetectUri` | `http://mapote.com/cgi-bin/ip.py` | Servicio externo para la deteccion automatica. |
| `ListenOn` | `""` | Interfaz de escucha (vacio: todas). |
| `GamePorts.pes6` | `10881` | Puerto del juego. No cambiar: el juego lo trae fijo. |
| `NetworkServer.mainService` / `networkMenuService` | `20200` / `20201` | Servicios de red. |
| `NetworkServer.loginService.pes6` / `we2007` | `20202` / `20203` | Servicios de login. |
| `WebInterface.port` | `8190` | Interfaz web interna de Sixserver (no publicar). |
| `DB.name`, `DB.user`, `DB.password` | `evo`, `changeme`, `changeme` | Marcadores. En el VPS se sobrescriben con `EVO_DB_*` (desde `MYSQL_*`). El compose local no las sobrescribe: usa esos valores del YAML, que no coinciden con los de su `db` (`evo_user` / `password`), por lo que Sixserver local solo conecta si editas el YAML (No verificado en el flujo local). |
| `DB.readServers`, `DB.writeServers` | `[db]` | Host de MySQL (nombre del servicio compose). |
| `DB.ConnectionPool.*` | 3 a 12 conexiones | Tamano del pool. |
| `Lobbies` | lista de 7 lobbies | **Respaldo.** Solo se usa si `evo_lobbies` no existe o esta vacia; el log de arranque indica `Lobbies: using N lobbies from db` o `... from yaml`. |
| `Debug`, `ComputeRanksInterval`, `StoreSettings`, `ShowStats`, `ServerName`, `Greeting`, `Roster.*` | ver archivo | Comportamiento general del servidor; sin relacion directa con `evo-next`. |

Cada elemento de `Lobbies` puede ser un nombre (`- Europe`) o un objeto
(`name`, `type`, `checkRosterHash`). `type` admite `noStats` o una lista de divisiones.

Tabla `evo_lobbies` (lo que escribe la web): `position`, `name` (unico, hasta 48
caracteres), `lobby_type` (`open`, `noStats` o divisiones separadas por coma entre `A`, `3B`,
`3A`, `2`, `1`), `show_matches`, `check_roster_hash`.

### `Sixserver/etc/conf/admin6.yaml`

| Clave | Valor en el repo | Descripcion |
|---|---|---|
| `AdminPort` | `8191` | Puerto HTTPS de la API de administracion. **No publicar.** |
| `AdminUser` | `admin` | En el VPS se sobrescribe con `EVO_ADMIN_USER` (`SIXSERVER_ADMIN_USER`). |
| `AdminPassword` | `yourpassword` | Marcador: en el VPS se sobrescribe con `EVO_ADMIN_PASSWORD` (`SIXSERVER_ADMIN_PASSWORD`, obligatoria). |
| `KeysDirectory` | `/opt/sixserver/etc/keys` | Certificado y clave TLS (autofirmados y publicos en el repo, expirados). |
| `XslFile` | `/opt/sixserver/web6/style.xsl` | Hoja de estilo de la API. |
| `FiveserverWebPort` | `8190` | Puerto de la interfaz web. |
| `FiveserverLogFile` | `/var/log/sixserver/sixserver.log` | Log de Sixserver (volumen `sixserver_logs`). |

`evo-next` usa de esta API un unico endpoint: `POST /restart` (autenticacion HTTP Basic). La
respuesta correcta es 202; Sixserver detiene el reactor al cabo de 1 segundo y Docker lo
reinicia.
