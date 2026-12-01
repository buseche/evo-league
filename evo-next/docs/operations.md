# Operacion

Todos los comandos se ejecutan desde la raiz del repositorio en el VPS. Se usa
`docker-compose.vps.yaml`, que lee todos sus valores del `.env` junto a el (ver
[deploy-vps.md](deploy-vps.md)). Las contrasenas de MySQL no se escriben en los comandos:
`docker compose exec` las toma del entorno del propio contenedor (`$MYSQL_ROOT_PASSWORD`,
`$MYSQL_DATABASE`). Para evitar repetir `-f`, puedes exportar
`COMPOSE_FILE=docker-compose.vps.yaml` en tu sesion.

Los contenedores no tienen nombre fijo: se llaman `<proyecto>-<servicio>-1`. Usa siempre
`docker compose ... logs|exec <servicio>` con el nombre del servicio (`db`, `sixserver`,
`evo-next`, `evo-stun`, `web`, `phpmyadmin`).

## Actualizar

```bash
git fetch origin
git log --oneline HEAD..origin/<rama>     # revisar que entra
git pull --ff-only
docker compose -f docker-compose.vps.yaml up -d --build
docker compose -f docker-compose.vps.yaml ps
curl -s http://127.0.0.1:8083/api/health
```

Lee la seccion de la version nueva en `CHANGELOG.md` antes de reconstruir.

- Antes de actualizar, haz un respaldo (ver abajo).
- `up -d --build` reconstruye solo las imagenes cuyo contexto cambio y recrea los contenedores
  afectados. Recrear `sixserver` **desconecta a los jugadores**.
- Las migraciones de `evo-next` (`evo-next/backend/migrations/`) se aplican solas al arrancar
  el contenedor. Son **solo hacia adelante**: no hay migracion inversa. Si una version nueva
  trae una migracion, volver a la anterior exige restaurar el respaldo de la base de datos.
- Tus valores especificos (contrasenas, IP, puertos) viven en `.env`, que esta fuera del control
  de versiones: `git pull` no lo toca ni choca con el. Si una version nueva agrega variables,
  el `CHANGELOG.md` lo indica y `.env.example` muestra el nombre y el valor por defecto; compose
  se niega a arrancar con un mensaje claro si falta una obligatoria.
- Para actualizar solo la web: `docker compose -f docker-compose.vps.yaml up -d --build evo-next`.

## Respaldos

La base de datos contiene todo: tablas legacy (`weblm_*`, `six_*`, etc.) y las de `evo-next`
(`evo_*`: sesiones, torneos, parches, lobbies, branding incluido el logo).

```bash
mkdir -p ~/backups
docker compose -f docker-compose.vps.yaml exec -T db sh -c 'mysqldump -uroot -p"$MYSQL_ROOT_PASSWORD" \
  --single-transaction --routines --triggers --default-character-set=utf8mb4 "$MYSQL_DATABASE"' \
  | gzip > ~/backups/evo-$(date +%F-%H%M).sql.gz
ls -lh ~/backups
```

Las comillas simples hacen que `$MYSQL_ROOT_PASSWORD` y `$MYSQL_DATABASE` los expanda el shell
del contenedor, por lo que la contrasena no queda en el historial. `-T` es obligatorio al
redirigir la salida (sin el, compose asigna un TTY y corrompe el volcado). Nota: `--single-transaction` solo da consistencia en tablas
InnoDB; las tablas legacy son MyISAM (por ejemplo `weblm_admin`), asi que para un volcado
perfectamente consistente puedes parar `sixserver` y `evo-next` unos segundos
(`docker compose -f docker-compose.vps.yaml stop sixserver evo-next`). No verificado el impacto
real en un servidor con trafico.

Verificar que el respaldo no esta vacio y contiene las tablas `evo_*`:

```bash
zcat ~/backups/evo-<fecha>.sql.gz | grep -c 'CREATE TABLE'
zcat ~/backups/evo-<fecha>.sql.gz | grep 'CREATE TABLE `evo_'
```

Programar con cron (ejemplo diario a las 04:00, conservando 14 dias; ajusta las rutas):

```cron
0 4 * * * cd /ruta/al/repositorio && docker compose -f docker-compose.vps.yaml exec -T db sh -c 'mysqldump -uroot -p"$MYSQL_ROOT_PASSWORD" --single-transaction "$MYSQL_DATABASE"' | gzip > /var/backups/evo-$(date +\%F).sql.gz && find /var/backups -name 'evo-*.sql.gz' -mtime +14 -delete
```

Copia los respaldos **fuera del VPS** (otro servidor o almacenamiento de objetos). Tambien
puedes respaldar el volumen `db_data`, pero el volcado SQL es la via soportada aqui.

### Restaurar

```bash
docker compose -f docker-compose.vps.yaml stop sixserver evo-next web
zcat ~/backups/evo-<fecha>.sql.gz | docker compose -f docker-compose.vps.yaml exec -T db sh -c 'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE"'
docker compose -f docker-compose.vps.yaml start sixserver evo-next web
```

El volcado trae `DROP TABLE IF EXISTS` por tabla, asi que restaura sobre la base existente.
Probar la restauracion en una base distinta antes de necesitarla es lo recomendable.

## Logs

```bash
docker compose -f docker-compose.vps.yaml logs -f evo-next
docker compose -f docker-compose.vps.yaml logs --tail 100 sixserver
docker compose -f docker-compose.vps.yaml logs --tail 50 evo-stun
docker compose -f docker-compose.vps.yaml logs --tail 50 db
```

- `evo-next`: nivel configurable con `RUST_LOG`. Los errores 5xx quedan como `ERROR ...
  response failed`.
- Sixserver escribe tambien en el volumen `sixserver_logs`
  (`/var/log/sixserver/sixserver.log`, rotacion diaria):
  `docker compose -f docker-compose.vps.yaml exec sixserver ls /var/log/sixserver`.
- Docker no limita el tamano de los logs por defecto: configura `log-opts` (`max-size`,
  `max-file`) en `/etc/docker/daemon.json` si el disco es pequeno (No verificado en este VPS).

## Reiniciar servicios

```bash
docker compose -f docker-compose.vps.yaml restart evo-next
docker compose -f docker-compose.vps.yaml restart evo-stun
docker compose -f docker-compose.vps.yaml restart sixserver   # desconecta a los jugadores
```

Tras cambiar `.env` hay que **recrear** los contenedores afectados, porque `restart` no relee
variables: `docker compose -f docker-compose.vps.yaml up -d evo-next` (o `sixserver`, `db`,
`web`). Sixserver lee su configuracion (YAML de la imagen mas las variables `EVO_*` del `.env`)
solo al arrancar. La contrasena de MySQL y `MYSQL_DATABASE` del `.env` **no** cambian una base
ya creada (ver [deploy-vps.md](deploy-vps.md#14-actualizar-un-despliegue-existente)).

## Aplicar lobbies: que ocurre

1. Un administrador edita los lobbies en la web; se guardan en `evo_lobbies`. La web muestra
   "Cambios pendientes de aplicar" con la diferencia entre lo configurado y lo que corre
   (`evo_lobbies_active`).
2. "Aplicar cambios (reiniciar servidor)" muestra cuantos jugadores hay en linea (dato de
   `six_stats`, aproximado, ~60 s de retraso) y pide confirmacion.
3. `evo-next` hace `POST /restart` a `SIXSERVER_ADMIN_URL`. Sixserver responde 202 y detiene su
   proceso al cabo de 1 segundo.
4. Docker (`restart: unless-stopped`) arranca de nuevo el contenedor; Sixserver lee
   `evo_lobbies`, registra el resultado en `evo_lobbies_active` y se anuncia.
5. **Efecto:** todos los jugadores conectados pierden la sesion y las partidas en curso se
   cortan. Avisar antes. Solo se permite un reinicio cada 30 s (un segundo intento inmediato
   responde 409 "restart already requested"). La web muestra "Reiniciando servidor..." y consulta
   el estado cada 3 s, hasta 30 veces (90 s), esperando que `evo_lobbies_active` coincida con
   lo configurado. Si no ocurre, aparece el aviso "El servidor no respondio con la nueva
   configuracion en 90 segundos" (ver [troubleshooting.md](troubleshooting.md)).

Si `evo_lobbies` esta vacia, Sixserver usa los lobbies del YAML. "Importar lobbies actuales"
copia los lobbies en ejecucion a la base de datos (solo cuando `evo_lobbies` esta vacia).

## Comprobaciones de salud

```bash
docker compose -f docker-compose.vps.yaml ps
curl -s http://127.0.0.1:8083/api/health        # {"ok":true,"data":{"db":true,"status":"ok"}}
docker compose -f docker-compose.vps.yaml exec db sh -c 'mysqladmin ping -uroot -p"$MYSQL_ROOT_PASSWORD"'
```

- `/api/health` responde 503 "database unavailable" si MySQL no responde.
- `GET /api/server/status` (requiere sesion iniciada) devuelve los jugadores en linea,
  aproximado.
- STUN desde otra maquina: ver [troubleshooting.md](troubleshooting.md#stun-no-responde).
- Tienen `healthcheck` `db` (`mysqladmin ping`, con la contrasena tomada del entorno del
  contenedor) y `web` (comprueba que el demonio `cron` corre). Los demas no lo definen.
- Los puertos publicados deben ser solo los de Sixserver (TCP), STUN (UDP) y `evo-next` en
  `127.0.0.1`: en la salida de `ps`, `db` y `web` solo muestran puertos sin `->` (expuestos en
  la red interna, no publicados) y 8191 no aparece.

## Rollback

1. Anota la version actual: `git rev-parse --short HEAD`.
2. Si la actualizacion **no** trajo migraciones nuevas: `git checkout <commit-anterior>` y
   `docker compose -f docker-compose.vps.yaml up -d --build`.
3. Si trajo migraciones (nuevos archivos en `evo-next/backend/migrations/`): las migraciones no
   se revierten. Restaura primero el respaldo previo a la actualizacion (seccion Restaurar) y
   luego vuelve al commit anterior y reconstruye. Se perderan los datos creados despues del
   respaldo.
4. Verifica con `/api/health` y el login.

Nota: `evo-next` valida al arrancar las migraciones aplicadas contra las que conoce el
binario; un binario antiguo con una base migrada por uno nuevo puede negarse a arrancar
(No verificado en este proyecto; es comportamiento habitual de sqlx).

## Disco y volumenes

| Volumen | Contenido |
|---|---|
| `db_data` | Datos de MySQL (crece con partidos y torneos). |
| `sixserver_logs` | Logs de Sixserver. |
| `cron_logs` | Logs de cron del sitio legacy. |

El nombre real lleva el prefijo del proyecto (`<proyecto>_db_data`, ver `docker volume ls`);
el proyecto es `COMPOSE_PROJECT_NAME` del `.env` o, si no existe, el nombre del directorio del
repositorio.

- `docker system df` muestra el uso; `docker image prune` elimina imagenes antiguas tras
  varias actualizaciones.
- **No** ejecutes `docker compose down -v` ni `docker volume rm`: borran la base de datos.
  `docker compose down` (sin `-v`) conserva los volumenes.
- El logo del sitio vive en la base de datos (`evo_branding`, maximo 1 MB), no en un volumen.

## Expiracion de baneos

`evo-next` ejecuta una tarea en segundo plano (`evo-next/backend/src/members/expiry.rs`) que
cada `BAN_EXPIRY_INTERVAL_SECS` segundos (por defecto 300) busca en `weblm_playerstatus` las
filas activas (`active = 'Y'`) con `expireDate` pasada (`expireDate > 0`) y:

- **Advertencias (`W`):** las marca como inactivas (`active = 'N'`).
- **Baneos (`B`):** si el jugador no tiene otro baneo activo, primero le devuelve
  `approved = 'yes'` (salvo que su registro este rechazado, `rejected = 1`, o que ya estuviera
  aprobado) y registra `member.ban_expired` en la auditoria (sin autor); despues marca la fila
  como inactiva. Si el proceso se cae entre ambos pasos, el siguiente barrido lo termina.

Los baneos permanentes (`expireDate = 0`) no vencen. El barrido es idempotente, no se solapa
consigo mismo y solo escribe en el log cuando cambia algo (`ban expiry sweep done`) o falla
(`ban expiry sweep failed` / `panicked`):

```bash
docker compose -f docker-compose.vps.yaml logs --tail 100 evo-next | grep "ban expiry"
```

Para **desactivarla** pon `BAN_EXPIRY_INTERVAL_SECS=0`: el arranque lo registra
(`ban expiry disabled`) y los baneos temporales quedaran activos hasta desbanear a mano. Un
valor no numerico o negativo impide arrancar `evo-next`. En el compose VPS se configura desde
`.env` (el compose la reenvia, ver [configuration.md](configuration.md)); recrea el servicio
(`up -d evo-next`) tras cambiarla.

La expiracion que hacia el cron legacy `cron/runDaily.php` **no se usa**: ese script no esta en
`docker/crontab`, asi que en Docker los baneos temporales nunca vencian antes de esta tarea. No lo
agregues al crontab: duplicaria el trabajo sin pasar por la auditoria ni por la proteccion de
rechazados. (`runDaily.php` hace ademas otras cosas, como limpieza de logs; No verificado el
efecto de no ejecutarlo.)

Un baneo vencido no desconecta ni reconecta nada en el juego: solo permite al jugador volver a
iniciar sesion en la web y en Sixserver.

## Retencion del registro de auditoria

La tabla `evo_audit_log` solo crece: no hay poda automatica. Cada accion de administracion
anade una fila de pocos cientos de bytes como maximo (`details` admite hasta 500 caracteres), asi
que su tamano es pequeno salvo uso muy intenso. Para limpiar entradas antiguas, haz antes un
respaldo (ver [Respaldos](#respaldos)) y borra con un filtro de fecha explicito (`created_at`
esta en UTC y tiene indice):

```bash
docker compose -f docker-compose.vps.yaml exec db sh -c \
  'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE" \
  -e "DELETE FROM evo_audit_log WHERE created_at < \"2026-01-01 00:00:00\" LIMIT 10000"'
```

Repite hasta que afecte 0 filas (el `LIMIT` evita bloqueos largos). Comprueba antes con
`SELECT COUNT(*) ... WHERE created_at < ...` y no ejecutes un `DELETE` sin `WHERE`. Las
filas borradas desaparecen tambien de la pantalla Auditoria.

## Reabrir el asistente y recuperar el acceso

El asistente de configuracion de la primera vez (ver
[deploy-vps.md](deploy-vps.md#10-primera-cuenta-de-administrador-asistente-de-configuracion))
**no requiere ninguna tarea programada** ni mantenimiento: el token vive solo en memoria y se
regenera en cada reinicio mientras el asistente es necesario.

Su estado se guarda en la tabla `evo_setup` (migracion `0007_evo_setup.sql`): una fila con
`id = 1`, `completed_at` (UTC) y `completed_by` (el `player_id` del superadministrador creado,
o `NULL` si se marco al detectar un administrador ya existente). Incluirla en los respaldos es
suficiente (forma parte de la base de datos). Para consultarla:

```bash
docker compose -f docker-compose.vps.yaml exec db sh -c \
  'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE" -e "SELECT * FROM evo_setup"'
```

**Volver a ejecutar el asistente no esta soportado, por diseno**: una vez que existe la fila, los
endpoints `/api/setup/verify`, `/checks` y `/complete` responden 404 y no hay forma de
reabrirlos desde la web. No borres la fila de `evo_setup` para intentarlo: no esta probado ni es
un procedimiento soportado (No verificado).

Para **recuperar el acceso** (perdiste la contrasena del unico administrador) usa el
procedimiento SQL de
[deploy-vps.md](deploy-vps.md#105-recuperacion-por-sql-acceso-perdido): registrar una cuenta e
insertar `admin_full = 'yes'` en `weblm_admin`. Si restauras un respaldo anterior al asistente
en una base sin administradores, el asistente vuelve a aparecer porque la fila de `evo_setup` no
existia en ese respaldo (No verificado).

## Cron del sitio legacy

El servicio `web` (PHP 5.5) no publica ningun puerto y no monta nada del host: solo existe
para ejecutar los cron de `cron/` que mantienen coherente a Sixserver (desconexiones, palabras
prohibidas, temporadas, reporte al ladder, mantenimiento, `updateTeamladder`). El sitio (`http/`)
y los scripts (`cron/`) se copian dentro de la imagen al construirla, asi que **tras
actualizar el repositorio hay que reconstruirla** (`up -d --build web`).

```bash
docker compose -f docker-compose.vps.yaml exec web pgrep -a cron      # demonio activo
docker compose -f docker-compose.vps.yaml exec web php /var/www/cron/setDisconnects.php
```

Los scripts leen la base de datos desde `EVO_DB_HOST`, `EVO_DB_NAME`, `EVO_DB_USER` y
`EVO_DB_PASSWORD` (inyectadas por compose desde `MYSQL_*`; `http/config.php` y
`cron/maintenance.sh` las usan y, sin ellas, conservan los valores del compose local). El
daemon cron no hereda el entorno del contenedor: el entrypoint lo vuelca en un archivo
`/usr/local/etc/evo-cron-env.sh` (modo 600) que el crontab carga con `BASH_ENV`. Los cron
usan el usuario de aplicacion (`MYSQL_USER`), no root.

Limitaciones conocidas (previas a este cambio, sin resolver aqui):

- `maintenance.sh` intenta reiniciar Sixserver con `kill -HUP` sobre un PID de
  `/opt/sixserver/sixserver.pid`, archivo que existe en el contenedor `sixserver`, no en `web`:
  el aviso "Sixserver not running or pid not found" aparece en su log
  (`/var/log/sixserver/maintenance.log`) y el reinicio no ocurre. Pone `maintenance=1`, espera
  20 minutos y vuelve a `0`. Para reiniciar usa el panel de administracion de `evo-next` o
  `docker compose ... restart sixserver`.
- `setWordBans.php` invoca `logtail`, que la imagen no incluye (No verificado su efecto en
  produccion).
- La zona horaria de PHP en la imagen legacy es `docker/php.ini`
  (`America/Argentina/Buenos_Aires`); `TZ` del `.env` solo afecta a los comandos de shell.
