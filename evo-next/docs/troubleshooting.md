# Solucion de problemas

Los mensajes de error de la API son JSON tipo RFC 7807 (`detail`, `status`, `title`). Los
`detail` citados abajo salen del codigo de `evo-next/backend/src`. Para cada caso, primero mira
`docker compose -f docker-compose.vps.yaml logs --tail 50 evo-next`.

## No puedo iniciar sesion

| Respuesta | `detail` | Causa y solucion |
|---|---|---|
| 401 | `invalid credentials` | Usuario o contrasena incorrectos. El login compara con el hash bcrypt de `weblm_players.pwd`. Tras varios fallos se bloquea temporalmente (429 `too many failed attempts, try again later`; el contador esta en memoria y se reinicia al reiniciar `evo-next`). |
| 403 | `account pending approval` | La cuenta esta pendiente (`approved` distinto de `'yes'` y no rechazada), normalmente por `AUTO_APPROVE=false`. Aprobarla desde Miembros (`/admin/members`, pestana Pendientes; requiere `players.approve`). |
| 403 | `registration rejected: <motivo>` (o `registration rejected` sin motivo) | Un moderador rechazo el registro y el `<motivo>` es el que escribio. Para reabrirla, Aprobar desde Miembros > Rechazados. |
| 403 | `account is banned` | Hay un baneo activo en `weblm_playerstatus` (`type='B'`, `active='Y'`, permanente o con `expireDate` futura). Desbanear desde Miembros > Baneados (requiere `players.ban`) o esperar a que venza (ver [Un baneo no vence](#un-baneo-no-vence)). Se evalua antes que la aprobacion, porque un baneo deja `approved = 'no'`. |
| 200 pero la sesion no se mantiene | (ninguno) | Cookie `Secure` sobre HTTP: con `COOKIE_SECURE=true` (por defecto) el navegador descarta la cookie si entras por `http://`. Accede por HTTPS (proxy de CloudPanel) o, solo para pruebas locales, `COOKIE_SECURE=false`. |
| 415 | `Content-Type must be application/json` | Un cliente HTTP externo no envia la cabecera JSON. |

**SEGURIDAD:** `setup/dbinit.sql` trae la cuenta `Admin` con la contrasena publica `changeme`. Antes
del asistente de configuracion, en una instalacion nueva cualquiera podia entrar como
administrador con `Admin` / `changeme` (verificado). Si tu despliegue se creo asi, inicia sesion
como administrador y pulsa **Desactivar cuenta Admin** en el banner de seguridad
([admin-guide.md](admin-guide.md#panel-de-seguridad)), o desactivala por SQL **solo si existe otro
administrador**:

```bash
docker compose -f docker-compose.vps.yaml exec db sh -c \
  'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE" \
  -e "UPDATE weblm_players SET approved=\"no\" WHERE player_id=1 AND name=\"Admin\""'
```

Un usuario recien registrado tambien puede recibir 409 `name is already registered` (el nombre
es unico sin distinguir mayusculas) o `this serial is already registered for that name`.

## 403 en pantallas de administracion

`missing permission <clave>` (por ejemplo `missing permission tournaments.manage`; en los
listados de miembros, `missing permission players.approve or players.ban`): la cuenta no tiene
el permiso que pide el endpoint. Asignale un rol que lo incluya desde Roles (`/admin/roles`, lo
hace un administrador; matriz en [admin-guide.md](admin-guide.md#roles-y-permisos)) o, si no queda
ningun administrador, usa la recuperacion por SQL (`weblm_admin` con `admin_full = 'yes'`,
[deploy-vps.md](deploy-vps.md#105-recuperacion-por-sql-acceso-perdido)). El primer
administrador de una instalacion nueva lo crea el asistente de configuracion. Los permisos se resuelven
en cada peticion; si la SPA sigue sin mostrar la entrada del menu, cierra sesion y vuelve a
entrar.

Otros 403/409 de la gestion de miembros y roles: `insufficient privileges for this member` (el
miembro tiene permisos que tu no tienes, por ejemplo un moderador sobre un administrador),
`cannot act on yourself`, `cannot change your own roles` y `cannot remove the last
administrator`.

## No encuentro el setup token en los logs

```bash
docker compose -f docker-compose.vps.yaml logs evo-next | grep -i "setup token"
```

Si no devuelve nada:

- **El asistente no es necesario.** El token solo se genera al arrancar cuando no existe un
  administrador real ni la fila marcadora en `evo_setup` (ver
  [El asistente no aparece](#el-asistente-no-aparece)).
- **Los logs rotaron o se recrearon** (`logs` solo muestra lo que Docker conserva; o usaste
  `--tail` con un numero pequeno). Reinicia el contenedor para generar un token **nuevo** (el
  anterior deja de valer):

  ```bash
  docker compose -f docker-compose.vps.yaml restart evo-next
  docker compose -f docker-compose.vps.yaml logs evo-next | grep -i "setup token"
  ```

- **El asistente paso a ser necesario con el servicio ya en marcha** (por ejemplo, se borro al
  ultimo administrador). El token solo se crea al arrancar: reinicia `evo-next` igualmente.
- El filtro `RUST_LOG` oculta el aviso si se baja por debajo de `warn`. (No verificado con
  valores concretos.)

## Setup token invalido o demasiados intentos (429)

| Respuesta | `detail` | Causa y solucion |
|---|---|---|
| 401 | `invalid setup token` | El token no coincide. Copialo del log mas reciente: **cambia en cada reinicio** de `evo-next`, asi que uno viejo ya no sirve. Se aceptan mayusculas o minusculas y espacios alrededor; el formato es `XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX`. |
| 429 | `too many failed attempts, try again later` | 10 intentos fallidos desde la misma IP en 15 minutos (el limitador es el mismo del login, en memoria, y los aciertos no cuentan). Espera 15 minutos o reinicia `evo-next`, lo que ademas genera un token nuevo. Detras del proxy la IP sale de `X-Forwarded-For`. |
| 404 | `resource not found` | El asistente ya termino (o no hacia falta): `verify`, `checks` y `complete` responden 404; solo `GET /api/setup/status` sigue respondiendo. |

## Una comprobacion del asistente falla

Solo las tres criticas (`database`, `schema`, `migrations`) pueden dar `fail` y bloquean el
paso; el resto da `warn` y se puede continuar. Tras corregir, pulsa "Volver a comprobar".

| Clave | Resultado | Que hacer |
|---|---|---|
| `database` | `fail` "No se pudo consultar la base de datos" | `evo-next` no puede leer MySQL: revisa `logs db`, `DATABASE_URL` y [Access denied](#access-denied-tras-cambiar-las-contrasenas-en-env). |
| `database` | `warn` por version distinta de 5.7 | MySQL 8: ver [MySQL 8 y la palabra reservada `rank`](#mysql-8-y-la-palabra-reservada-rank). |
| `schema` | `fail` "Faltan tablas: ..." | No se cargo el esquema legacy (`setup/dbinit.sql` solo corre en volumenes vacios); ver la seccion 7 de [deploy-vps.md](deploy-vps.md#7-base-de-datos-esquema-inicial). |
| `migrations` | `fail` "Migraciones sin aplicar" | Falta la tabla `evo_setup`: [Las migraciones fallan al arrancar](#las-migraciones-fallan-al-arrancar). |
| `sixserver_stats` | `warn` "six_stats esta vacia" | Normal en una instalacion nueva sin partidas. |
| `sixserver_running` | `warn` "todavia no ha reportado sus lobbies" | Sixserver aun no arranco o no escribe en `evo_lobbies_active`: `docker compose -f docker-compose.vps.yaml logs sixserver --tail 50`. |
| `sixserver_admin` | `warn` "reinicio desde el panel no configurado" | Faltan `SIXSERVER_ADMIN_URL`, `_USER` o `_PASSWORD`: [501 "restart is not configured"](#501-restart-is-not-configured). |
| `sixserver_admin` | `warn` "Sixserver rechazo las credenciales" | HTTP 401/403 de la API de Sixserver: las credenciales de `.env` no coinciden con las que Sixserver recibe (`EVO_ADMIN_*`). |
| `sixserver_admin` | `warn` "Sixserver no responde" | Red, TLS o contenedor caido: [game server admin API unreachable](#game-server-admin-api-unreachable-502) y [Errores TLS](#errores-tls-y-sixserver_admin_tls_insecure). |
| `sixserver_admin_password` | `warn` | La clave es de ejemplo o tiene menos de 12 caracteres: genera otra con `openssl rand -hex 24`, actualiza `.env` y recrea. |
| `default_admin` | `warn` | Informativo: el asistente desactivara la cuenta `Admin` al terminar. |
| `cookies` | `warn` "COOKIE_SECURE esta activo pero se accede por http" | El navegador descartara la cookie de sesion. Entra por HTTPS (proxy de CloudPanel). Solo para pruebas locales pon `COOKIE_SECURE=false`. |
| `cookies` | `warn` "Se accede por https pero COOKIE_SECURE esta desactivado" | Pon `COOKIE_SECURE=true` (o quita la variable) y recrea `evo-next`. |

La comprobacion `cookies` mira la cabecera `X-Forwarded-Proto` que envia el proxy: si el proxy
no la envia, una web servida por HTTPS se interpreta como `http`. (No verificado con la
configuracion real de CloudPanel.)

## El asistente no aparece

El asistente se muestra solo si no existe la fila marcadora en `evo_setup` **y** no hay un
administrador real (aprobado, con rol `admin` en `evo_user_roles` o `admin_full = 'yes'` en
`weblm_admin`, y que no sea la cuenta de fabrica `Admin` mientras siga con `changeme`). En un
despliegue ya en uso, la fila marcadora se escribe de forma perezosa al encontrar otro
administrador. Comprobaciones:

```bash
docker compose -f docker-compose.vps.yaml exec db sh -c \
  'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE" -e "
  SELECT * FROM evo_setup;
  SELECT player_id, admin_full FROM weblm_admin;
  SELECT player_id, role FROM evo_user_roles;
  SELECT player_id, name, approved FROM weblm_players WHERE player_id IN (SELECT player_id FROM weblm_admin)"'
```

- `evo_setup` con una fila (`completed_by` `NULL` si se marco al detectar un administrador
  existente): el asistente termino o no hacia falta y **no vuelve a aparecer** por diseno.
- Si la web te manda a `/login` y no a `/setup`, es el caso normal de una instalacion ya
  configurada. Si la consulta de `GET /api/setup/status` falla, la SPA asume que no hace falta y
  muestra el login (nunca te bloquea).
- Si perdiste el acceso, no hay forma de reabrir el asistente: usa la
  [recuperacion por SQL](deploy-vps.md#105-recuperacion-por-sql-acceso-perdido).

## 409 al crear el superadministrador

| `detail` | Causa y solucion |
|---|---|
| `name is already registered` | El nombre ya existe en `weblm_players`. La cuenta de fabrica `Admin` ocupa `Admin` sin distinguir mayusculas (`admin`, `ADMIN`...): elige otro nombre. |
| `this serial is already registered for that name` | El `hash6` calculado (serial + nombre + contrasena) ya existe. Cambia los datos o deja el serial en blanco. |
| `checks failed` | Una comprobacion critica (`database`, `schema`, `migrations`) fallo al finalizar: vuelve al paso 2. |
| `another setup operation is in progress` | Otra finalizacion tiene el bloqueo `evo_setup` (espera hasta 10 s): reintenta en unos segundos. |

Los errores de formato dan 422: `name must be 1-20 characters: letters, digits, '_', '.' or '-'`,
`password must be 1-72 bytes and contain no NUL` (los caracteres no ASCII cuentan por bytes) o un
mensaje del serial.

## Un baneo no vence

Un baneo con duracion lo cierra la tarea de expiracion de `evo-next`, no el cron legacy
(`cron/runDaily.php` no esta en `docker/crontab`). Revisa:

1. `BAN_EXPIRY_INTERVAL_SECS`: con `0` la tarea esta desactivada (el log de arranque dice
   `ban expiry disabled (BAN_EXPIRY_INTERVAL_SECS=0)`); el valor por defecto es `300`. Se
   configura desde `.env` (el compose VPS la reenvia, ver [configuration.md](configuration.md)):
   recrea el servicio (`up -d evo-next`) tras cambiarla.
2. El intervalo: el baneo se cierra en el siguiente barrido despues de `expireDate`, hasta
   `BAN_EXPIRY_INTERVAL_SECS` segundos tarde.
3. El baneo era permanente (`expireDate = 0`): no vence nunca, hay que desbanear a mano.
4. Errores del barrido: `docker compose -f docker-compose.vps.yaml logs evo-next | grep "ban expiry"`
   (`ban expiry sweep failed` o `panicked`).
5. Si el jugador tiene otro baneo activo, no se restaura hasta que venzan todos.
6. Si su registro fue rechazado (`rejected = 1`), vencer el baneo no lo aprueba: queda Rechazado.

## Un jugador baneado sigue en linea en el juego

Esperado: Sixserver comprueba `approved` solo al iniciar sesion en el juego. El baneo cierra la
sesion web de inmediato, pero una conexion de juego ya abierta sigue hasta que el jugador se
desconecte (No verificado en un servidor en marcha). Para echarlo, reinicia Sixserver
(desconecta a todos los jugadores). Al reconectar ya no podra entrar.

## "game server admin API unreachable" (502)

Al aplicar lobbies, `POST /api/admin/server/restart` responde 502
`game server admin API unreachable`. El mismo mensaje cubre **cualquier** fallo hacia
Sixserver: conexion, DNS, TLS, timeout (3 s conexion / 5 s total) y tambien una respuesta no 2xx
(por ejemplo 401). El detalle real esta solo en el log de `evo-next`
(`game server restart failed` / `sixserver admin request failed`).

Causas frecuentes:

1. `sixserver` no esta corriendo: `docker compose -f docker-compose.vps.yaml ps` y
   `docker compose -f docker-compose.vps.yaml logs sixserver`.
2. `SIXSERVER_ADMIN_URL` mal escrita. Debe usar el nombre del servicio, no `localhost`:
   `https://sixserver:8191` (el puerto 8191 no esta publicado, solo existe en `evo_net`).
3. Credenciales distintas entre `evo-next` y Sixserver: ambos las toman de las mismas variables
   del `.env` (`SIXSERVER_ADMIN_USER` / `SIXSERVER_ADMIN_PASSWORD`), asi que solo divergen si
   cambiaste el `.env` y recreaste uno de los dos servicios. Sixserver responde 401 y la web lo
   muestra como 502. Recrea ambos: `docker compose -f docker-compose.vps.yaml up -d sixserver evo-next`.
   Si ves que Sixserver usa el valor del YAML (`admin` / `yourpassword`), comprueba en su log la
   linea `admin6.yaml: overridden from environment: AdminPassword, AdminUser`.
4. TLS: el certificado de Sixserver es autofirmado; ver abajo.
5. `evo-next` y `sixserver` no comparten red (solo si cambiaste el compose; ambos deben estar en
   `evo_net`).

Prueba desde dentro de la red (no verificado en el VPS real; usa `-k` por el certificado
autofirmado). Si la imagen de `evo-next` no incluye `curl`, usa otro contenedor en `evo_net`:

```bash
docker run --rm --network <proyecto>_evo_net curlimages/curl -sk -o /dev/null -w '%{http_code}\n' https://sixserver:8191/
```

El nombre de la red lo da `docker network ls` (prefijo: `COMPOSE_PROJECT_NAME` o el nombre del directorio del repositorio).

## 501 "restart is not configured"

Faltan `SIXSERVER_ADMIN_URL`, `SIXSERVER_ADMIN_USER` o `SIXSERVER_ADMIN_PASSWORD` (los tres son
necesarios; una variable vacia cuenta como ausente). Define las tres en `.env` y **recrea** el
contenedor: `docker compose -f docker-compose.vps.yaml up -d evo-next`. La pantalla de lobbies
deja el boton de aplicar deshabilitado y lo explica.

Otros errores del mismo flujo: 422 `confirm must be true` (la peticion debe llevar
`{"confirm": true}`), 409 `restart already requested` (otro reinicio en los ultimos 30 s) y
409 `lobbies are already configured` / `nothing running to import` al importar lobbies actuales.

## Errores TLS y `SIXSERVER_ADMIN_TLS_INSECURE`

La API de administracion de Sixserver (`https://sixserver:8191`) usa el certificado de
`Sixserver/etc/keys`: autofirmado, **publico** (esta en el repositorio) y **expirado**. Con
`SIXSERVER_ADMIN_TLS_INSECURE=false` (por defecto) la verificacion falla y el reinicio da 502.

- Solucion aceptada: `SIXSERVER_ADMIN_TLS_INSECURE=true`, **solo** porque el trafico va por la
  red privada de compose. Nunca publiques el puerto 8191 ni uses ese certificado hacia
  Internet.
- Valores validos: `true` o `false`; otro (por ejemplo `maybe`) hace fallar el arranque con
  `invalid value for SIXSERVER_ADMIN_TLS_INSECURE`. Solo se interpreta si las tres
  `SIXSERVER_ADMIN_*` estan definidas.
- Alternativa mas estricta: generar un certificado propio en `Sixserver/etc/keys`
  (`servercert.pem`, `serverkey.pem`) y reiniciar Sixserver (No verificado).

## Puerto 8191

No se publica y no debe publicarse (es la API de administracion con credenciales basicas y TLS
publico). Si `docker ps` o `ss -tlnp` muestran 8191 escuchando en `0.0.0.0`, quita ese mapeo de
puertos del compose y cierralo en el firewall. Solo `evo-next` lo usa, por la red interna.

## STUN no responde

Sintoma: los jugadores conectan al servidor pero no pueden establecer partidos entre ellos, o
la prueba UDP da timeout.

1. Contenedor arriba y puertos enlazados: `docker compose -f docker-compose.vps.yaml logs evo-stun` debe mostrar
   `stun listening` para los puertos 3478 y 3479. Si dice `STUN_PUBLIC_IP is required` o
   `is not an IPv4 address`, corrige `STUN_PUBLIC_IP` en `.env` y recrea.
2. Firewall: abre **UDP** 3478-3479 (TCP no sirve). Comprueba tambien el firewall del proveedor.
3. Prueba desde otra maquina con Python (sustituye `<IP_DEL_VPS>`):

   ```python
   import socket, os
   s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.settimeout(3)
   s.sendto(b"\x00\x01\x00\x00" + os.urandom(16), ("<IP_DEL_VPS>", 3478))
   print(hex(int.from_bytes(s.recvfrom(512)[0][:2], "big")))
   ```

   La respuesta correcta es `0x101`. (Comprobado en local con la imagen construida; hacia el
   VPS real No verificado.)
4. El responder solo contesta Binding Requests simples; los paquetes con CHANGE-REQUEST o mal
   formados se descartan en silencio, como hace `stun.pes6.es`.
5. El `hosts` del jugador debe tener `<IP_DEL_VPS> stun.pes6.es`.

## MySQL 8 y la palabra reservada `rank`

Sintoma: la creacion de perfiles en el juego se cuelga o Sixserver falla con errores SQL cerca de
`rank`. Causa: Sixserver usa `rank` como nombre de columna sin entrecomillar
(`Sixserver/lib/fiveserver/data6.py`, consultas con `sp.rank`), y en MySQL 8 es palabra
reservada. Solucion: usar **MySQL 5.7**, como hace `docker-compose.vps.yaml` (imagen
`mysql:5.7`). No apuntes Sixserver al MySQL 8 del host. Cambiar de version con datos
existentes exige volcar y restaurar la base de datos.

## Las migraciones fallan al arrancar

Sintoma: `evo-next` se reinicia en bucle; `docker compose -f docker-compose.vps.yaml logs evo-next` muestra `fatal: ...` con un
error de migracion o de conexion.

- **No conecta:** la `DATABASE_URL` (construida con `MYSQL_*` o `EVO_NEXT_DATABASE_URL`)
  es incorrecta: el host debe ser `db`, no `localhost`; la contrasena no debe tener caracteres que
  requieran codificacion en una URL (usa `openssl rand -hex 24`); y el usuario, la contrasena y
  la base deben ser los que **ya existen en el volumen** (`MYSQL_*` solo se aplican al crear
  el volumen; ver [deploy-vps.md](deploy-vps.md#14-actualizar-un-despliegue-existente)). Probar
  con el usuario de aplicacion, sin escribir la contrasena en el shell:
  `docker compose -f docker-compose.vps.yaml exec db sh -c 'mysql -u"$MYSQL_USER" -p"$MYSQL_PASSWORD" "$MYSQL_DATABASE" -e "select 1"'`
  (si falla aqui, el problema esta en MySQL y no en `evo-next`; este comando usa el valor del
  contenedor, que puede diferir del de la base si cambiaste `.env` despues de crear el volumen).
- **MySQL aun no listo:** el compose espera al `healthcheck` de `db`; si lo cambiaste, reinicia
  `evo-next`.
- **Esquema legacy no cargado:** `setup/dbinit.sql` se importa unicamente en un volumen nuevo
  (MySQL ignora `docker-entrypoint-initdb.d` si el directorio de datos ya tiene contenido); en una base ya creada hay que cargarlo a mano.
  Ver [deploy-vps.md](deploy-vps.md#7-base-de-datos-esquema-inicial).
- **Permisos:** el usuario de `DATABASE_URL` debe poder `CREATE TABLE` en la base.
- **Version de MySQL:** las migraciones estan escritas para MySQL 5.7.
- Las migraciones solo avanzan. No edites a mano las tablas `evo_*` ni la tabla de control
  `_sqlx_migrations`; si una migracion quedo a medias, restaura el respaldo.

## El option file se rechaza (422)

Mensajes (`detail`) del importador de parches:

| Mensaje | Significado |
|---|---|
| `unexpected option file size: expected N bytes, got M` | El archivo no es un option file de PES6 PC o esta truncado/ampliado. Debe ser el `KONAMI-WIN32PES6OPT` original, sin editar ni comprimir. |
| `option file is corrupted or not a PES6 PC option file (checksum mismatch in block N)` | El checksum de un bloque no coincide: archivo danado, modificado con otra herramienta, o de otra version/plataforma. Vuelve a copiarlo desde `Documentos\KONAMI\Pro Evolution Soccer 6\save\folder1\`. |
| `the upload is empty` | Subida de 0 bytes. |
| 413 `upload exceeds 5 MB` | El archivo supera 5 MB. |
| 415 `Content-Type must be application/octet-stream` | Cliente externo sin la cabecera correcta (la web la envia sola). |

Para CSV: la cabecera debe contener `team_index` y `name`
(`CSV header must contain team_index and name`). Para JSON: `teams` es obligatorio. Los indices
deben ser enteros de 0 a 2147483647 y `kind` debe ser `club` o `national`.

Si el proxy de CloudPanel rechaza la subida antes de llegar a `evo-next` (413 de Nginx con el
HTML del proxy), aumenta `client_max_body_size` del sitio a 5 MB o mas (No verificado en
CloudPanel).

## Logo rechazado

`logo must be a PNG, JPEG, GIF or WebP`: el contenido no es una de esas imagenes (los SVG se
rechazan siempre). Tambien falla si pesa mas de 1 MB.

## Se queda en "Reiniciando servidor..."

La pantalla de lobbies espera hasta 90 s (30 consultas cada 3 s) a que `evo_lobbies_active`
coincida con `evo_lobbies`. Luego muestra "El servidor no respondio con la nueva configuracion
en 90 segundos". Causas:

1. Sixserver **no volvio**: `docker compose -f docker-compose.vps.yaml logs sixserver --tail 100` y `docker ps`. Si el
   contenedor esta detenido, `docker compose -f docker-compose.vps.yaml up -d sixserver`.
   Revisa la politica de reinicio: el servicio debe tener `restart: unless-stopped` (lo trae
   el compose); si lo arrancaste con otro `docker run` sin `--restart`, Docker no lo
   levanta y la web espera para siempre.
2. Sixserver volvio pero **fallo al leer la base de datos** y uso el YAML: busca en su log
   `Lobbies: using N lobbies from yaml` en lugar de `from db`. Revisa que `MYSQL_DATABASE`, `MYSQL_USER` y `MYSQL_PASSWORD` del `.env`
   sean los de la base real (Sixserver las recibe como `EVO_DB_*`; el log nombra la clave
   sobrescrita `DB`, nunca su valor) y que existan las tablas `evo_lobbies` (las crea `evo-next` al migrar).
3. Tardo mas de 90 s en arrancar (maquina lenta): recarga la pagina; el estado se refresca.
4. El reinicio nunca se pidio (la peticion dio 502/501): mira el mensaje de error de la
   pantalla y las secciones anteriores.
5. Los nombres de lobby cambiaron al ser normalizados por Sixserver (se recortan espacios) y no
   coinciden con `evo_lobbies` (No verificado; ver `Sixserver/lib/fiveserver/lobbies_db.py`).

## Politica de reinicio de Docker

- Todos los servicios del compose usan `restart: unless-stopped`: se levantan tras un fallo,
  tras reiniciar el VPS (si `docker` arranca con el sistema: `systemctl enable docker`) y tras
  el `reactor.stop` que provoca el reinicio de lobbies.
- Un contenedor que **tu detienes** con `docker stop`/`compose stop` no se levanta solo hasta
  que lo arranques (o reinicies el demonio de Docker).
- Si un contenedor esta en bucle de reinicios (`Restarting` en `docker ps`), mira
  `docker logs` antes de insistir: casi siempre es configuracion (variable obligatoria
  ausente, puerto ya en uso, base de datos inaccesible).

## El contador de jugadores en linea no cuadra

Es un dato de `six_stats` que Sixserver actualiza cada ~60 s y no lleva marca de tiempo:
puede ir atrasado y, si Sixserver cayo, no se pone a cero. No es un fallo de la web.

## Los resultados de torneo automaticos no aparecen

El enlazador corre cada `LINKER_INTERVAL_SECS` (60 s por defecto). Para enlazar, el partido de
Sixserver debe ser 1v1 terminado, entre los dos jugadores del partido pendiente, sin enlazar a
otro partido y posterior al instante de referencia; en eliminatoria a partido unico los empates se ignoran, la vuelta de un
cruce solo se enlaza cuando la ida ya esta jugada y el global no queda igualado (los penales los carga un admin).
Mientras tanto se puede cargar el resultado a mano. `docker compose -f docker-compose.vps.yaml logs evo-next` registra los fallos
por partido.

## Compose no arranca: "required variable ... is missing a value"

Falta una variable obligatoria en `.env` (`MYSQL_ROOT_PASSWORD`, `MYSQL_DATABASE`, `MYSQL_USER`,
`MYSQL_PASSWORD`, `SIXSERVER_ADMIN_USER`, `SIXSERVER_ADMIN_PASSWORD`, `STUN_PUBLIC_IP`). El
mensaje nombra la variable. Comprueba que `.env` esta junto a `docker-compose.vps.yaml` (compose
no lo busca en el directorio desde el que lanzas el comando) y valida con
`docker compose -f docker-compose.vps.yaml config -q`.

## "Access denied" tras cambiar las contrasenas en `.env`

`MYSQL_ROOT_PASSWORD`, `MYSQL_USER`, `MYSQL_PASSWORD` y `MYSQL_DATABASE` solo los lee MySQL al
inicializar un directorio de datos vacio. Cambiarlos en `.env` despues no modifica la base: los
servicios (Sixserver, `evo-next`, cron) recibiran la contrasena nueva y MySQL seguira esperando
la antigua. Vuelve al valor original, o cambia la contrasena dentro de MySQL (`ALTER USER`) y
despues el `.env`, y recrea los servicios (`up -d`).

## El cron del sitio legacy no hace nada

1. `docker compose -f docker-compose.vps.yaml exec web pgrep -a cron` debe listar el demonio
   (el `healthcheck` de `web` lo comprueba).
2. Ejecuta un script a mano: `docker compose -f docker-compose.vps.yaml exec web php /var/www/cron/setDisconnects.php`.
   Un `Access denied for user ...` significa credenciales distintas de las de la base (ver
   arriba); `Failed opening required '/config.php'` indica una imagen antigua sin
   `docker/cli-docroot.php` (reconstruye con `up -d --build web`).
3. Los scripts van con `> /dev/null`: sus errores no se guardan. Los logs de aplicacion estan en
   `/var/www/html/log/` dentro del contenedor.
4. `maintenance.sh` no puede reiniciar Sixserver (ver
   [operations.md](operations.md#cron-del-sitio-legacy)).

