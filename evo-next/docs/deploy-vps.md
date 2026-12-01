# Despliegue en un VPS (Debian/Ubuntu + Docker + CloudPanel)

Guia para dejar evo-next, Sixserver y STUN funcionando desde cero con
`docker-compose.vps.yaml`. CloudPanel actua como proxy inverso con Let's Encrypt **solo para la
web**: los puertos de Sixserver y STUN son TCP/UDP crudo y **no** pasan por el proxy.

Convenciones: `<IP_DEL_VPS>` es la IP publica del servidor, `<DOMINIO>` el dominio de la web
(por ejemplo `pes6.ejemplo.com`), y los valores entre `<...>` los generas tu.

> **SEGURIDAD:** la base inicial trae la cuenta `Admin` con la contrasena `changeme`. Lee el
> aviso de la [seccion 7](#7-base-de-datos-esquema-inicial) y completa el asistente de la
> [seccion 10](#10-primera-cuenta-de-administrador-asistente-de-configuracion) cuanto antes.

Los pasos marcados **No verificado** dependen del VPS real o de la interfaz de CloudPanel y no
pudieron probarse al redactar esta guia. Todo lo demas se contrasto contra el repositorio; los
comandos de compilacion y arranque de `evo-next` y `evo-stun` se probaron con Docker local.

## 1. Requisitos previos

- VPS Debian 12 / Ubuntu 22.04 o superior, arquitectura x86_64 (los servicios `db`, `web` y
  `phpmyadmin` fuerzan `platform: linux/amd64`). Memoria sugerida: 2 GB o mas, porque compilar
  Rust consume memoria (No verificado el minimo exacto).
- Docker Engine y el plugin Compose v2 (`docker compose`, no `docker-compose`). Se necesita
  Compose 2.17 o superior (`additional_contexts` para la imagen del cron legacy; probado con
  2.35.1, No verificado el minimo exacto):

  ```bash
  docker --version
  docker compose version
  ```

- CloudPanel instalado, con el dominio `<DOMINIO>` apuntando por DNS (registro A) a
  `<IP_DEL_VPS>`.
- `git` y `openssl`.
- El VPS no debe tener ya algo escuchando en los puertos 10881, 20200-20203 (TCP) ni
  3478-3479 (UDP).
- No hace falta MySQL en el host: la base de datos corre en un contenedor MySQL 5.7 aislado.

## 2. Firewall

Abrir solo lo necesario:

| Puerto | Proto | Para que |
|---|---|---|
| 22 | TCP | SSH (ya abierto) |
| 80, 443 | TCP | CloudPanel (Let's Encrypt y la web) |
| 10881 | TCP | Juego PES6 |
| 20200-20203 | TCP | Servicios de red de Sixserver (main, menu, login PES6, login WE2007) |
| 3478-3479 | UDP | STUN (`evo-stun`) |

**Nunca** abrir ni publicar: 8191 (API de administracion de Sixserver), 3306 (MySQL), 8190
(interfaz web de Sixserver). El compose VPS no los publica; el firewall debe mantenerlos
cerrados de todos modos.

Ejemplo con `ufw` (adaptar si usas el firewall de CloudPanel o de tu proveedor):

```bash
sudo ufw allow 22/tcp
sudo ufw allow 80,443/tcp
sudo ufw allow 10881/tcp
sudo ufw allow 20200:20203/tcp
sudo ufw allow 3478:3479/udp
sudo ufw enable
```

Aviso: Docker inserta sus propias reglas de iptables y puede saltarse `ufw` para los puertos
publicados. Por eso el compose VPS publica `evo-next` y phpMyAdmin (opcional) solo en `127.0.0.1`, y la
web legacy no publica nada. No cambies `EVO_NEXT_BIND` ni `PHPMYADMIN_BIND` a `0.0.0.0`.

## 3. Clonar el repositorio

Clona donde quieras: `docker-compose.vps.yaml` usa solo rutas **relativas a si mismo**
(contextos de construccion `./Sixserver`, `./evo-next`, `./evo-next/stun`, `./docker`,
`./http`, `./cron` y el montaje `./setup`), de modo que el stack se localiza solo desde el
directorio del clon. No hay rutas absolutas que editar.

```bash
git clone https://github.com/buseche/evo-league.git
cd evo-league
git checkout <rama-o-tag-a-desplegar>
```

Los comandos de esta guia se ejecutan desde la raiz del clon. Compose lee el archivo `.env`
que esta junto al compose (no el del directorio desde donde lanzas el comando), asi que
tambien funciona con `docker compose -f /ruta/al/clon/docker-compose.vps.yaml ...` desde otro
directorio (verificado).

## 4. Que contiene el stack

| Servicio | Funcion | Puertos publicados |
|---|---|---|
| `db` | MySQL 5.7 | ninguno |
| `sixserver` | Servidor online de PES6 | `10881`, `20200`-`20203` (TCP) |
| `evo-stun` | Responder STUN | `3478`, `3479` (UDP) |
| `evo-next` | Web nueva (API Rust + SPA) | `127.0.0.1:8083` (configurable) |
| `web` | Sitio PHP legacy **solo como ejecutor de cron** | ninguno |
| `phpmyadmin` | Administracion de la BD, **opcional** (perfil `tools`) | `127.0.0.1:8082` |

El sitio PHP antiguo ya no se expone: `web` no publica puertos ni monta directorios del host.
Se mantiene encendido porque sus cron (`cron/`) son los que mantienen coherente a Sixserver
(ver [operations.md](operations.md#cron-del-sitio-legacy)). El sitio y los scripts se copian a
la imagen desde `./http` y `./cron` al construirla.

La configuracion de Sixserver ya no se monta desde el repositorio: la imagen trae los valores
por defecto de `Sixserver/etc/conf/*.yaml` y el compose los sobrescribe con variables de
entorno `EVO_*` tomadas del `.env` (credenciales de la base de datos, IP anunciada y
credenciales de administracion). Con ninguna variable definida, Sixserver se comporta
exactamente como antes (es lo que ocurre en `docker-compose.yaml`, el compose local).
Nunca se escribe ningun valor secreto en el log; solo los nombres de las claves sobrescritas.

## 5. Generar secretos

Genera valores aleatorios fuertes en hexadecimal: la contrasena de MySQL se inserta en una URL
(`DATABASE_URL` de `evo-next`) y no debe contener caracteres que requieran codificacion
(`@ : / # % ?`). Con `openssl rand -hex` nunca los tiene.

```bash
openssl rand -hex 24   # MYSQL_ROOT_PASSWORD
openssl rand -hex 24   # MYSQL_PASSWORD
openssl rand -hex 24   # SIXSERVER_ADMIN_PASSWORD
```

Guardalos en un gestor de contrasenas. No los pegues en el chat ni los subas al repositorio.

## 6. Variables de entorno (`.env`)

```bash
cp .env.example .env
chmod 600 .env
${EDITOR:-nano} .env
```

`.env.example` documenta cada variable. `.env` esta en `.gitignore` (solo se versiona
`.env.example`). Resumen:

| Variable | Obligatoria | Por defecto | Uso |
|---|---|---|---|
| `MYSQL_ROOT_PASSWORD` | Si | - | Contrasena root de MySQL (solo `db`). |
| `MYSQL_DATABASE` | Si | - | Nombre de la base de datos. |
| `MYSQL_USER`, `MYSQL_PASSWORD` | Si | - | Usuario de aplicacion: lo usan Sixserver, `evo-next` y los cron. |
| `SIXSERVER_ADMIN_USER`, `SIXSERVER_ADMIN_PASSWORD` | Si | - | Credenciales de la API de administracion de Sixserver (8191, no publicada); `evo-next` las usa para reiniciar. |
| `STUN_PUBLIC_IP` | Si | - | IPv4 publica que anuncia `evo-stun`. |
| `SIXSERVER_PUBLIC_IP` | No | `STUN_PUBLIC_IP` | IP que Sixserver anuncia a los clientes. |
| `SIXSERVER_PORT_GAME`, `_MAIN`, `_MENU`, `_LOGIN`, `_LOGIN_WE` | No | `10881`, `20200`-`20203` | Solo el puerto del **host**; los clientes llevan los del contenedor fijos. |
| `STUN_PORT_1`, `STUN_PORT_2` | No | `3478`, `3479` | Puertos UDP del host. |
| `EVO_NEXT_BIND` | No | `127.0.0.1:8083` | Direccion:puerto del host para `evo-next`. |
| `COOKIE_SECURE` | No | `true` | `false` solo para probar por `http://` directo. |
| `AUTO_APPROVE`, `SESSION_TTL_HOURS`, `LINKER_INTERVAL_SECS` | No | `true`, `168`, `60` | Ver [configuration.md](configuration.md). |
| `EVO_NEXT_DATABASE_URL` | No | construida con `MYSQL_*` | URL completa si la contrasena exige codificacion. |
| `SIXSERVER_ADMIN_URL` | No | `https://sixserver:8191` | URL interna de la API de administracion. |
| `SIXSERVER_ADMIN_TLS_INSECURE` | No | `true` | Acepta el certificado autofirmado de Sixserver. |
| `PHPMYADMIN_BIND` | No | `127.0.0.1:8082` | Solo con `--profile tools`. |
| `TZ` | No | `UTC` | Zona horaria de `db`, `sixserver` y `web`. |
| `COMPOSE_PROJECT_NAME` | No | nombre del directorio | Prefijo de volumenes y red. |

Notas:

- Si falta una variable obligatoria, `docker compose` se niega a continuar con un mensaje del
  tipo `required variable MYSQL_PASSWORD is missing a value: set MYSQL_PASSWORD in .env`
  (verificado). Para comprobar el archivo sin arrancar nada:
  `docker compose -f docker-compose.vps.yaml config -q`.
- `SIXSERVER_ADMIN_TLS_INSECURE=true` es aceptable **solo** porque el trafico va por la red
  privada de compose hacia `sixserver:8191`. La clave TLS de `Sixserver/etc/keys` es publica y
  esta expirada.
- `COOKIE_SECURE` vale `true` por defecto: la sesion solo funciona sobre HTTPS (el proxy de
  CloudPanel). Probar la web por `http://` directo no mantiene la sesion salvo que lo pongas a
  `false`.
- `MYSQL_DATABASE`, `MYSQL_USER` y las dos contrasenas de MySQL solo se aplican **al crear el
  volumen de datos**. Ver "Actualizar un despliegue existente".
- El `.env` no debe llevar comillas ni espacios alrededor del `=`.

## 7. Base de datos: esquema inicial

`./setup` se monta en `/docker-entrypoint-initdb.d` del contenedor `db`. MySQL ejecuta esos
scripts **solo cuando el directorio de datos esta vacio** (volumen nuevo): en el primer
arranque se carga `setup/dbinit.sql` (esquema legacy) sobre `MYSQL_DATABASE`. En
una base ya inicializada se ignora y **no** se vuelve a ejecutar (ni sobrescribe nada).

Comprobar tras el primer arranque (seccion 8):

```bash
docker compose -f docker-compose.vps.yaml exec db sh -c \
  'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE" -e "SHOW TABLES"' | head
```

Si el volumen ya existia pero vacio de esquema, carga el esquema a mano:

```bash
docker compose -f docker-compose.vps.yaml exec -T db sh -c \
  'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE"' < setup/dbinit.sql
```

Las migraciones de `evo-next` (`evo-next/backend/migrations/0001` a `0007`, tablas `evo_*`) se
aplican **solas** al arrancar `evo-next`; no hay que ejecutarlas a mano. Solo avanzan (no hay
migraciones de vuelta atras).

> **SEGURIDAD: cuenta `Admin` con contrasena por defecto.** `setup/dbinit.sql` inserta la cuenta
> legacy `Admin` (player 1, aprobada, con `admin_full = 'yes'` en `weblm_admin`) con la
> contrasena publica `changeme`. Antes del asistente de configuracion, en una instalacion nueva
> **cualquiera podia iniciar sesion como administrador** con `Admin` / `changeme` (verificado).
> Con el asistente (seccion 10) esa cuenta se desactiva al crear tu superadministrador. Si ya
> tienes un despliegue creado desde ese volcado, ver
> [Despliegues existentes](#104-despliegues-existentes-actualizacion) y el aviso de seguridad
> de la guia del administrador: inicia sesion y usa el boton del banner, o desactiva la cuenta
> por SQL **despues de comprobar que existe otro administrador**:
>
> ```bash
> docker compose -f docker-compose.vps.yaml exec db sh -c \
>   'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE" \
>   -e "UPDATE weblm_players SET approved=\"no\" WHERE player_id=1 AND name=\"Admin\""'
> ```
>
> Las sesiones abiertas de una cuenta no aprobada dejan de ser validas, asi que el `UPDATE` basta.
> Desactivar esta cuenta sin otro administrador te deja sin acceso: en ese caso usa primero el
> asistente o la recuperacion de la seccion 10.5.

**MySQL 5.7 es obligatorio.** Con MySQL 8, Sixserver falla porque `rank` es palabra
reservada (se usa como nombre de columna sin entrecomillar en
`Sixserver/lib/fiveserver/data6.py`, por ejemplo `sp.rank`). No cambies la imagen
`mysql:5.7`.

## 8. Construir y levantar

```bash
docker compose -f docker-compose.vps.yaml up -d --build
docker compose -f docker-compose.vps.yaml ps
```

La primera compilacion de Rust (imagenes `evo-next` y `evo-stun`) tarda varios minutos. Con un
volumen nuevo, `db` carga `setup/dbinit.sql` antes de pasar a `healthy`; el resto de servicios
esperan a ese estado.

No omitas `web` aunque no uses el sitio PHP antiguo: es el ejecutor de los cron que Sixserver
necesita (ver [operations.md](operations.md#cron-del-sitio-legacy)). phpMyAdmin no arranca salvo
que lo pidas con el perfil `tools`:

```bash
docker compose -f docker-compose.vps.yaml --profile tools up -d phpmyadmin
```

Verificar arranque:

```bash
docker compose -f docker-compose.vps.yaml logs evo-next --tail 20      # debe mostrar "listening on 0.0.0.0:8090"
docker compose -f docker-compose.vps.yaml logs evo-stun --tail 5       # "stun listening" en 3478 y 3479
docker compose -f docker-compose.vps.yaml logs sixserver --tail 30
docker compose -f docker-compose.vps.yaml exec sixserver grep -i 'overridden\|Lobbies' /var/log/sixserver/sixserver.log
curl -s http://127.0.0.1:8083/api/health   # o el puerto de EVO_NEXT_BIND
```

La ultima orden devuelve `{"ok":true,"data":{"db":true,"status":"ok"}}` (comprobado con la imagen real).

En una instalacion nueva, `logs evo-next` incluye ademas el aviso con el `SETUP TOKEN` del
asistente de configuracion: lo necesitas en la seccion 10.

## 9. Proxy inverso en CloudPanel

**No verificado** (depende de la version de CloudPanel; los nombres de menus pueden variar).

1. En CloudPanel: **Sites > Add Site > Create a Reverse Proxy Site**.
2. Domain Name: `<DOMINIO>`. Reverse Proxy Url: `http://127.0.0.1:8083`.
3. Crear el sitio. Luego, en el sitio: **SSL/TLS > Actions > New Let's Encrypt Certificate**
   y marcar `<DOMINIO>`.
4. WebSockets no son necesarios: la aplicacion usa solo HTTP.
5. Comprobar: `https://<DOMINIO>/api/health` devuelve `{"ok":true,"data":{"db":true,"status":"ok"}}`, y `https://<DOMINIO>/` muestra la SPA.

El proxy debe enviar la cabecera `X-Forwarded-For` (Nginx de CloudPanel lo hace por defecto,
No verificado): la limitacion de intentos de login y el registro de IP la usan para distinguir
clientes. Sin proxy de confianza esa cabecera es falsificable.

El puerto `8083` solo escucha en `127.0.0.1`, por lo que la web **no** es accesible desde fuera
sin pasar por el proxy.

## 10. Primera cuenta de administrador (asistente de configuracion)

La primera vez que arranca `evo-next` sobre una base **sin ningun administrador real**, la web
muestra un asistente en `/setup` que crea el superadministrador. No hay variables de `.env`
para esto: ni usuario ni contrasena del administrador se configuran en archivos, y no hay que
tocar SQL.

Un "administrador real" es una cuenta aprobada con el rol `admin` en `evo_user_roles` o con
`admin_full = 'yes'` en `weblm_admin`, **distinta** de la cuenta de fabrica `Admin` mientras esta
siga activa con la contrasena `changeme`. Una base nueva cargada desde `setup/dbinit.sql` solo
tiene esa cuenta de fabrica, de modo que el asistente aparece.

### 10.1 Obtener el token de un solo uso

Al arrancar, si el asistente hace falta, `evo-next` genera un token aleatorio y lo escribe **solo
en su log**, dentro de un aviso de varias lineas:

```bash
docker compose -f docker-compose.vps.yaml logs evo-next | grep -i "setup token"
```

La linea tiene este formato (6 grupos de 5 caracteres, sin `0`, `O`, `1` ni `I`):

```
SETUP TOKEN: XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX
```

- El token vive solo en la memoria del proceso: **cambia en cada reinicio** de `evo-next` y no se
  guarda en la base de datos, en disco ni lo devuelve ninguna API.
- Solo se genera (y solo se muestra) mientras el asistente es necesario. Si no aparece, ver
  [troubleshooting.md](troubleshooting.md#no-encuentro-el-setup-token-en-los-logs).
- Quien lee el log del servidor demuestra control del VPS: por eso el token no se envia por
  ningun otro canal. Se acepta en mayusculas o minusculas y con espacios alrededor.

### 10.2 Recorrer el asistente

Abre `https://<DOMINIO>/`: mientras el asistente es necesario, **cualquier ruta redirige a
`/setup`**. Son cuatro pasos:

1. **Verificacion.** Pega el token. Con un token incorrecto la API responde 401 `invalid setup
   token`; tras 10 fallos desde la misma IP en 15 minutos responde 429 (ver
   [troubleshooting.md](troubleshooting.md#setup-token-invalido-o-demasiados-intentos-429)).
2. **Comprobaciones.** El asistente ejecuta 9 comprobaciones y las muestra como correcta
   (`ok`), aviso (`warn`) o fallo (`fail`). **Solo un `fail` bloquea** el boton Continuar; los
   avisos no. Tras corregir algo, pulsa "Volver a comprobar".

   | Clave | Que comprueba | `ok` | `warn` / `fail` y que hacer |
   |---|---|---|---|
   | `database` | Version de MySQL (`SELECT VERSION()`) | `5.7.x` | `warn` si no es 5.7 (con MySQL 8 la palabra reservada `rank` rompe Sixserver): vuelve a `mysql:5.7`, ver [troubleshooting.md](troubleshooting.md#mysql-8-y-la-palabra-reservada-rank). `fail` si no se puede consultar la base: revisa `DATABASE_URL` y el estado de `db`. |
   | `schema` | Existen las tablas heredadas `weblm_players`, `weblm_admin`, `weblm_playerstatus`, `six_profiles`, `six_matches`, `six_matches_played`, `six_stats` | todas presentes | `fail` ("Faltan tablas: ..."): el esquema legacy no se cargo; ver seccion 7 para cargar `setup/dbinit.sql`. |
   | `migrations` | Existe la tabla `evo_setup` (migracion `0007`) | "N tablas evo_ presentes" | `fail` ("Migraciones sin aplicar"): las migraciones de `evo-next` no corrieron; mira `logs evo-next` y [troubleshooting.md](troubleshooting.md#las-migraciones-fallan-al-arrancar). |
   | `sixserver_stats` | `six_stats` tiene filas | Sixserver ya escribio estadisticas | `warn` si esta vacia: normal en una instalacion nueva que nadie ha usado; no bloquea. |
   | `sixserver_running` | `evo_lobbies_active` tiene filas | Sixserver reporto sus lobbies | `warn` si todavia no los reporto: revisa `logs sixserver`; no bloquea. |
   | `sixserver_admin` | Sondea la API de administracion de Sixserver con `SIXSERVER_ADMIN_*` | "Sixserver responde" | `warn`: "reinicio desde el panel no configurado" (faltan variables `SIXSERVER_ADMIN_*`), "Sixserver rechazo las credenciales" (HTTP 401/403: las credenciales de `.env` no coinciden con las de Sixserver) o "Sixserver no responde" (red, TLS o contenedor caido; ver [troubleshooting.md](troubleshooting.md#game-server-admin-api-unreachable-502)). |
   | `sixserver_admin_password` | La contrasena `SIXSERVER_ADMIN_PASSWORD` no es de ejemplo | "Clave configurada" (o "No aplica" si el reinicio no esta configurado) | `warn` si es de ejemplo (`yourpassword`, `CHANGE_ME`, `changeme`, `password`) o tiene menos de 12 caracteres: genera una con `openssl rand -hex 24`, actualiza `.env` y recrea los servicios. |
   | `default_admin` | La cuenta de fabrica `Admin` sigue activa con `changeme` | "La cuenta por defecto no esta activa" | `warn`: "se desactivara al terminar"; es informativo, el propio asistente la desactiva. |
   | `cookies` | `COOKIE_SECURE` es coherente con como accedes (cabecera `X-Forwarded-Proto`) | coherente | `warn` si `COOKIE_SECURE=true` y entras por `http` (el navegador no conservara la sesion) o si entras por `https` con `COOKIE_SECURE=false` (la cookie no es `Secure`). Accede por HTTPS con `COOKIE_SECURE=true` (lo normal tras CloudPanel). |

   Al completar el asistente, el servidor vuelve a ejecutar solo las tres comprobaciones criticas
   (`database`, `schema`, `migrations`): si alguna falla, responde 409 `checks failed`.
3. **Superadministrador.** Rellena:
   - **Nombre de usuario:** 1-20 caracteres: letras, digitos, `_`, `.`, `-`. El nombre `Admin`
     (en cualquier combinacion de mayusculas) esta ocupado por la cuenta de fabrica y da 409
     `name is already registered`; elige otro.
   - **Contrasena:** de 1 a 72 **bytes** (los caracteres no ASCII ocupan mas de un byte) y sin
     NUL. Se pide dos veces. Es la misma clave que usaras en PES6 si juegas con esta cuenta.
   - **Serial de PES6 (opcional):** rellenalo **solo si este administrador tambien jugara** en el
     servidor: con el serial se calcula el `hash6` que Sixserver usa para el login del juego.
     Sin serial, `serial6` y `hash6` quedan vacios, igual que en la cuenta de fabrica (la
     cuenta administra la web, pero no puede iniciar sesion en el juego).
4. **Listo.** Pulsa "Entrar al panel": la sesion ya esta iniciada.

### 10.3 Que ocurre al terminar

En una sola operacion protegida por un bloqueo de MySQL (`GET_LOCK('evo_setup')`), de modo que
dos finalizaciones simultaneas producen un solo administrador:

- Se crea la cuenta en `weblm_players` (aprobada, correo `n/a`).
- Se le concede el rol `admin` **explicito** en `evo_user_roles` (`granted_by` queda `NULL`).
- Se escribe `setup.complete` en el registro de auditoria (`evo_audit_log`).
- Se inserta la fila marcadora en `evo_setup` (`id = 1`, con `completed_by`): desde entonces el
  asistente no vuelve a aparecer.
- Se inicia la sesion del nuevo administrador (cookie `evo_session`).
- La cuenta de fabrica `Admin` se **desactiva solo si su contrasena sigue siendo `changeme`**
  (`approved = 'no'`, `rejected = 1`, motivo "Cuenta por defecto desactivada", y se cierran sus
  sesiones) y se registra `setup.default_admin_disabled`. Si el administrador de fabrica ya
  tenia otra contrasena, no se toca. La desactivacion es de mejor esfuerzo: si fallara, el
  administrador sigue creado y el banner de seguridad (ver [admin-guide.md](admin-guide.md#panel-de-seguridad))
  ofrece desactivarla.
- El token se borra de la memoria. Los endpoints `/api/setup/verify`, `/checks` y `/complete`
  pasan a responder 404; solo `/api/setup/status` sigue respondiendo (`{"required":false}`).

### 10.4 Despliegues existentes (actualizacion)

El asistente **no** aparece en un despliegue que ya tiene otro administrador real: la fila de
`evo_setup` se escribe de forma perezosa la primera vez que el servidor consulta el estado y
encuentra un administrador (`NULL` en `completed_by`). Si la cuenta de fabrica `Admin` sigue
activa con `changeme`, ese administrador ve el banner de seguridad en el panel con un boton para
desactivarla (ver [admin-guide.md](admin-guide.md#panel-de-seguridad)).

Si el despliegue existente **solo** tiene la cuenta de fabrica como administradora, el asistente
si aparece: es el mismo caso que una instalacion nueva.

### 10.5 Recuperacion por SQL (acceso perdido)

Usa este procedimiento **solo para recuperar el acceso**: perdiste la contrasena del unico
administrador, o el asistente ya no esta disponible (no hay un segundo administrador y no puedes
reabrirlo; el asistente **no** se puede volver a ejecutar, ver
[operations.md](operations.md#reabrir-el-asistente-y-recuperar-el-acceso)). Para una instalacion
nueva usa el asistente.

1. Registra una cuenta nueva en `https://<DOMINIO>/register` (necesita el **serial de PES6**, 20
   caracteres alfanumericos, porque el registro calcula el `hash6`). Con `AUTO_APPROVE` por
   defecto (`true`) queda aprobada y con sesion iniciada.
2. Averigua tu `player_id`:

   ```bash
   docker compose -f docker-compose.vps.yaml exec db sh -c \
     'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE" \
     -e "SELECT player_id, name FROM weblm_players WHERE name = \"<TU_USUARIO>\""'
   ```

3. Concede el rol (`admin_full = 'yes'` equivale al rol administrador; `admin_ban` y
   `mod_full` quedan por defecto en `no`):

   ```bash
   docker compose -f docker-compose.vps.yaml exec db sh -c \
     'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE" \
     -e "INSERT INTO weblm_admin (player_id, admin_full) VALUES (<PLAYER_ID>, \"yes\")"'
   ```

4. Cierra sesion y vuelve a entrar: aparece el menu de administracion.

`admin_full = 'yes'` en `weblm_admin` sigue funcionando y da a la cuenta el rol **administrador**
(todos los permisos). Es la bandera legacy: se lee en solo lectura y no se puede quitar desde la
web. Los demas roles (`moderator`, `organizer` y administradores adicionales) los asigna un
administrador desde la pantalla **Roles** (`/admin/roles`, menu lateral); ver
[admin-guide.md](admin-guide.md#roles-y-permisos). Un administrador **no puede cambiar sus
propios roles** ni quitar al ultimo administrador. `mod_full = 'yes'` equivale al rol moderador y
`admin_ban = 'yes'` concede solo el permiso `players.ban`.

## 11. Archivo hosts de los jugadores

Los clientes de PES6 encuentran el servidor por nombre de host. Cada jugador agrega estas
lineas a su archivo `hosts` (en Windows: `C:\Windows\System32\drivers\etc\hosts`, como
administrador):

```
<IP_DEL_VPS> pes6gate-ec.winning-eleven.net
<IP_DEL_VPS> stun.pes6.es
```

Origen: la primera linea sale de `Sixserver/web/form-sample.html` (el repositorio original
mencionaba un `http/files/hosts.txt` que **no existe** en este repo, aunque `http/top.php` lo
enlaza); la segunda, de `evo-next/stun/README.md`. **No verificado** en un cliente real que no
hagan falta otros nombres de host.

## 12. Lista de comprobacion del primer arranque

- [ ] `curl -s http://127.0.0.1:8083/api/health` responde `ok` y la web carga por HTTPS.
- [ ] Completaste el asistente de la seccion 10 (token del log, comprobaciones, superadministrador)
      y ves el menu de administracion.
- [ ] La cuenta de fabrica `Admin` / `changeme` ya no puede iniciar sesion (el login responde 403
      `account pending approval` o `registration rejected: ...`; prueba en una ventana privada).
- [ ] Importa un parche (Administracion > Parches) con el option file; ver
      [admin-guide.md](admin-guide.md).
- [ ] Administracion > Lobbies: usa "Importar lobbies actuales" (si la lista esta vacia
      y Sixserver los reporto) o crea los tuyos, y pulsa "Aplicar cambios (reiniciar servidor)". El reinicio desconecta a todos.
- [ ] Tras el reinicio, `docker compose -f docker-compose.vps.yaml logs sixserver --tail 50` no muestra errores y la lista
      activa coincide con la configurada.
- [ ] Crea un torneo de prueba y sortealo.
- [ ] Desde un PC con el `hosts` modificado, PES6 conecta, hace login y ve los lobbies.
      (No verificado; requiere el cliente real.)
- [ ] STUN responde desde fuera del VPS (ver
      [troubleshooting.md](troubleshooting.md#stun-no-responde)).
- [ ] Haz un primer respaldo (ver [operations.md](operations.md#respaldos)).

## 13. Endurecimiento posterior a la instalacion

- [ ] El asistente de configuracion esta completado y la cuenta `Admin` / `changeme` esta desactivada (seccion 10).
- [ ] Ningun `CHANGE_ME` queda en `.env`: contrasenas de MySQL y de administracion de
      Sixserver generadas con `openssl rand -hex 24`.
- [ ] `docker compose -f docker-compose.vps.yaml ps` y `ss -tlnp` confirman que 8191, 8190,
      3306 y la web legacy no estan publicados.
- [ ] phpMyAdmin apagado salvo cuando lo necesites (`--profile tools`) y nunca expuesto sin
      autenticacion adicional; usa un tunel SSH
      (`ssh -L 8082:127.0.0.1:8082 usuario@<IP_DEL_VPS>`).
- [ ] `.env` con permisos 600 y fuera del control de versiones; no hay nada que editar en
      archivos versionados, asi que `git status` queda limpio.
- [ ] Firewall activo solo con los puertos de la seccion 2.
- [ ] Respaldo automatico de la base de datos programado (cron) y restauracion probada.
- [ ] Docker configurado para arrancar con el sistema (`systemctl enable docker`); los
      contenedores usan `restart: unless-stopped`.
- [ ] Actualizaciones del sistema operativo y renovacion de Let's Encrypt activas
      (CloudPanel la renueva solo, No verificado).

## 14. Actualizar un despliegue existente

Aplica si ya tenias el stack funcionando con la version anterior de `docker-compose.vps.yaml`
(rutas absolutas, `db` con base y usuario `pes6`, `sixserver` con el directorio
`Sixserver/etc/conf` montado y credenciales escritas en el compose y en los YAML).

1. **Respaldo** de la base de datos (ver [operations.md](operations.md#respaldos)).
2. **Conserva tus datos reutilizando el volumen.** El nombre del volumen era
   `<proyecto-antiguo>_db_data`. Averigualo con `docker volume ls | grep db_data` y, en el
   `.env` nuevo, fija `COMPOSE_PROJECT_NAME=<proyecto-antiguo>` (el prefijo, sin `_db_data`).
   Si no lo haces, compose crea un volumen nuevo y vacio y `db` cargara `dbinit.sql` en una
   base en blanco (tus datos siguen en el volumen antiguo, pero no se usan).
3. **Credenciales de MySQL: deben coincidir con las que ya existen en el volumen.** El compose
   antiguo creo la base `pes6`, el usuario `pes6` y las contrasenas que tu editaste. Pon en el
   `.env`: `MYSQL_DATABASE=pes6`, `MYSQL_USER=pes6`, `MYSQL_PASSWORD=<la misma de antes>` y
   `MYSQL_ROOT_PASSWORD=<la misma de antes>`. MySQL no cambia ni crea usuarios sobre un
   directorio de datos ya existente: si pones valores distintos, `evo-next`, Sixserver y los cron
   fallaran con "Access denied". (Si prefieres rotarlas, cambia primero las contrasenas dentro
   de MySQL con `ALTER USER` y despues el `.env`; No verificado en este despliegue.)
4. **Cambios del esquema inicial:** `./setup` solo se carga en volumenes vacios; en el tuyo no
   se ejecuta nada. Las migraciones `evo_*` siguen aplicandose solas.
5. **Sixserver:** pasa a usar el `Sixserver/etc/conf` de la imagen mas las variables `EVO_*`. Lo
   que antes tenias editado en esos YAML y ahora esta en el `.env`: `ServerIP` (a
   `SIXSERVER_PUBLIC_IP`, o `STUN_PUBLIC_IP` si es la misma), `DB.*` (a `MYSQL_*`) y
   `AdminUser` / `AdminPassword` (a `SIXSERVER_ADMIN_USER` / `_PASSWORD`). Restaura los YAML
   del repositorio a su version original (`git checkout -- Sixserver/etc/conf` si los habias
   editado) para que `git pull` no choque. Cualquier otra personalizacion que hubieras hecho en
   ellos (`ServerName`, `Greeting`, `Roster`, ...) ya no se lee desde el host: hay que
   incorporarla al YAML del repositorio y reconstruir. Un `banned6.yaml` creado por el admin
   de Sixserver vivia en ese directorio montado y no se conserva (la lista de baneos solo la
   modifica la API de administracion de Sixserver, que `evo-next` no usa; copia el archivo si
   existe antes de actualizar: `Sixserver/etc/conf/banned6.yaml`).
6. **Web legacy:** `web` ya no monta `htdocs` del host ni publica el puerto 8081: el proxy
   inverso que apuntaba a `127.0.0.1:8081` dejara de funcionar, y la web publica pasa a ser
   `evo-next`. Sus cron usan ahora las variables `EVO_DB_*` en lugar de `root` / `password`.
7. Los **contenedores ya no tienen nombre fijo** (antes `evo_db`, `evo_next`, ...): usa
   `docker compose exec|logs <servicio>`. Antes de hacer `git pull`, deten el stack antiguo con
   su propio compose (conserva los volumenes; **nunca** `-v`):

   ```bash
   docker compose -f docker-compose.vps.yaml down      # aun con la version antigua del archivo
   git pull --ff-only
   cp .env.example .env && chmod 600 .env              # completa los valores (pasos 2, 3 y 5)
   docker compose -f docker-compose.vps.yaml up -d --build
   ```

8. Si tu proxy inverso apuntaba a otro puerto de `evo-next`, fija `EVO_NEXT_BIND` en el `.env`.
9. Verifica con la lista de la seccion 12.

Todo este procedimiento de actualizacion **No esta verificado** contra un despliegue real: se
comprobo el arranque en limpio (volumen nuevo) y la logica de las variables, no la migracion
desde el compose anterior.
