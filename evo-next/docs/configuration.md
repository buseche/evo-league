# Referencia de configuracion

## evo-next (backend)

Fuente: `evo-next/backend/src/config.rs`. El proceso falla al arrancar si falta
`DATABASE_URL` o si un valor no se puede interpretar (el mensaje nombra la variable).

| Variable | Obligatoria | Por defecto | Descripcion |
|---|---|---|---|
| `DATABASE_URL` | Si | (ninguno) | URL MySQL, por ejemplo `mysql://pes6:<pass>@db:3306/pes6`. Vacia equivale a ausente. En el compose VPS se alimenta desde `EVO_NEXT_DATABASE_URL`. |
| `BIND_ADDR` | No | `0.0.0.0:8090` | Direccion y puerto de escucha dentro del contenedor. El compose publica `127.0.0.1:8083 -> 8090`. |
| `STATIC_DIR` | No | `./static` | Directorio de la SPA compilada. La imagen lo fija en `/app/static`. |
| `SESSION_TTL_HOURS` | No | `168` | Duracion de la sesion en horas (7 dias). |
| `AUTO_APPROVE` | No | `true` | Si es `true`, las cuentas nuevas quedan aprobadas y con sesion iniciada. Con `false` quedan pendientes (`approved = 'no'`) y el login responde 403 "account pending approval". La aprobacion se hace en la base de datos (`weblm_players.approved = 'yes'`). |
| `COOKIE_SECURE` | No | `true` | Marca la cookie `evo_session` como `Secure`. Poner `false` solo para pruebas por HTTP plano; detras de HTTPS dejar `true`. |
| `LINKER_INTERVAL_SECS` | No | `60` | Cada cuantos segundos se enlazan los partidos 1v1 terminados de Sixserver con los partidos pendientes de torneos. |
| `SIXSERVER_ADMIN_URL` | No | vacio | URL base de la API de administracion de Sixserver; debe empezar por `http://` o `https://` (si no, falla el arranque). Ejemplo: `https://sixserver:8191`. |
| `SIXSERVER_ADMIN_USER` | No | vacio | `AdminUser` de `admin6.yaml`. |
| `SIXSERVER_ADMIN_PASSWORD` | No | vacio | `AdminPassword` de `admin6.yaml`. No se recorta y nunca se escribe en logs. |
| `SIXSERVER_ADMIN_TLS_INSECURE` | No | `false` | `true` acepta el certificado autofirmado de Sixserver. Solo se evalua si las tres variables anteriores estan definidas. Valores admitidos: `true` / `false`. |
| `RUST_LOG` | No | `info,tower_http=info` | Filtro de logs (`tracing`). |

Reglas de las variables `SIXSERVER_ADMIN_*`:

- Las tres (`URL`, `USER`, `PASSWORD`) deben estar definidas y no vacias a la vez. Si falta
  alguna, el reinicio desde el panel queda **deshabilitado**: `POST /api/admin/server/restart`
  responde 501 "restart is not configured". No es un error de arranque (el compose VPS pasa
  valores vacios por defecto).
- El cliente no sigue redirecciones, no usa proxies y tiene timeouts de 3 s (conexion) y 5 s
  (total).

### Compose local vs. VPS

| Aspecto | `docker-compose.yaml` (local) | `docker-compose.vps.yaml` (VPS) |
|---|---|---|
| `DATABASE_URL` | fijo: `mysql://evo_user:password@db:3306/evo` | desde `EVO_NEXT_DATABASE_URL` (obligatoria) |
| `COOKIE_SECURE` | `false` fijo | no se pasa: `true` |
| `SIXSERVER_ADMIN_*` | fijos: `https://sixserver:8191`, `admin`, `yourpassword`, TLS insecure `true` | desde variables de entorno (opcionales) |
| Publicacion de `evo-next` | `8090:8090` | `127.0.0.1:8083:8090` |

Los valores del compose local (`password`, `yourpassword`) son **solo para desarrollo local**.

## evo-stun

Fuente: `evo-next/stun/src/main.rs` y `evo-next/stun/README.md`.

| Variable | Obligatoria | Por defecto | Descripcion |
|---|---|---|---|
| `STUN_PUBLIC_IP` | Si | (ninguno) | Direccion IPv4 publica que se anuncia en SOURCE/CHANGED-ADDRESS. Si no es IPv4 valida el proceso termina con error. |
| `STUN_PORTS` | No | `3478,3479` | Puertos UDP a escuchar, separados por coma. El compose los fija en `"3478,3479"`; si los cambias, ajusta tambien `ports:`. |
| `RUST_LOG` | No | `info` | Filtro de logs. |

## Variables solo de `docker-compose.vps.yaml`

| Variable | Obligatoria | Pasa a |
|---|---|---|
| `STUN_PUBLIC_IP` | Si | `evo-stun` |
| `EVO_NEXT_DATABASE_URL` | Si | `evo-next` como `DATABASE_URL` |
| `SIXSERVER_ADMIN_URL`, `SIXSERVER_ADMIN_USER`, `SIXSERVER_ADMIN_PASSWORD` | No | `evo-next` |
| `SIXSERVER_ADMIN_TLS_INSECURE` | No (`false`) | `evo-next` |

Compose falla con "required variable ... is missing a value" si faltan las dos obligatorias.

## Sixserver: claves YAML relevantes

### `Sixserver/etc/conf/sixserver.yaml`

| Clave | Valor en el repo | Descripcion |
|---|---|---|
| `ServerIP` | `auto` | IP que Sixserver anuncia a los clientes. `auto` consulta `IpDetectUri`; en un VPS conviene fijar la IP publica. |
| `IpDetectUri` | `http://mapote.com/cgi-bin/ip.py` | Servicio externo para la deteccion automatica. |
| `ListenOn` | `""` | Interfaz de escucha (vacio: todas). |
| `GamePorts.pes6` | `10881` | Puerto del juego. No cambiar: el juego lo trae fijo. |
| `NetworkServer.mainService` / `networkMenuService` | `20200` / `20201` | Servicios de red. |
| `NetworkServer.loginService.pes6` / `we2007` | `20202` / `20203` | Servicios de login. |
| `WebInterface.port` | `8190` | Interfaz web interna de Sixserver (no publicar). |
| `DB.name`, `DB.user`, `DB.password` | `evo`, `changeme`, `changeme` | Credenciales de la base de datos. En el compose VPS: `pes6`, `pes6`, la contrasena elegida. En el compose local: base `evo`, usuario `evo_user`, contrasena `password`. |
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
| `AdminUser` | `admin` | Debe coincidir con `SIXSERVER_ADMIN_USER`. |
| `AdminPassword` | `yourpassword` | Marcador: **cambiar siempre**. Debe coincidir con `SIXSERVER_ADMIN_PASSWORD`. |
| `KeysDirectory` | `/opt/sixserver/etc/keys` | Certificado y clave TLS (autofirmados y publicos en el repo, expirados). |
| `XslFile` | `/opt/sixserver/web6/style.xsl` | Hoja de estilo de la API. |
| `FiveserverWebPort` | `8190` | Puerto de la interfaz web. |
| `FiveserverLogFile` | `/var/log/sixserver/sixserver.log` | Log de Sixserver (volumen `sixserver_logs`). |

`evo-next` usa de esta API un unico endpoint: `POST /restart` (autenticacion HTTP Basic). La
respuesta correcta es 202; Sixserver detiene el reactor al cabo de 1 segundo y Docker lo
reinicia.
