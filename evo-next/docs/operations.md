# Operacion

Todos los comandos se ejecutan desde la raiz del repositorio en el VPS. Se usa
`docker-compose.vps.yaml`; sustituye `<ROOT_PASS>` por la contrasena root de MySQL. Para evitar
repetir `-f`, puedes exportar `COMPOSE_FILE=docker-compose.vps.yaml` en tu sesion.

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
- Si cambiaste `docker-compose.vps.yaml` o `Sixserver/etc/conf/*.yaml` en el servidor (con
  tus contrasenas), `git pull` puede chocar con esos cambios. Resuelve el conflicto
  conservando tus valores; no los descartes.
- Para actualizar solo la web: `docker compose -f docker-compose.vps.yaml up -d --build evo-next`.

## Respaldos

La base de datos contiene todo: tablas legacy (`weblm_*`, `six_*`, etc.) y las de `evo-next`
(`evo_*`: sesiones, torneos, parches, lobbies, branding incluido el logo).

```bash
mkdir -p ~/backups
docker exec evo_db sh -c 'mysqldump -uroot -p"$MYSQL_ROOT_PASSWORD" \
  --single-transaction --routines --triggers --default-character-set=utf8mb4 pes6' \
  | gzip > ~/backups/pes6-$(date +%F-%H%M).sql.gz
ls -lh ~/backups
```

`$MYSQL_ROOT_PASSWORD` lo toma el contenedor de su propio entorno, por lo que la contrasena no
queda en el historial del shell. Nota: `--single-transaction` solo da consistencia en tablas
InnoDB; las tablas legacy son MyISAM (por ejemplo `weblm_admin`), asi que para un volcado
perfectamente consistente puedes parar `sixserver` y `evo-next` unos segundos
(`docker compose -f docker-compose.vps.yaml stop sixserver evo-next`). No verificado el impacto
real en un servidor con trafico.

Verificar que el respaldo no esta vacio y contiene las tablas `evo_*`:

```bash
zcat ~/backups/pes6-<fecha>.sql.gz | grep -c 'CREATE TABLE'
zcat ~/backups/pes6-<fecha>.sql.gz | grep 'CREATE TABLE `evo_'
```

Programar con cron (ejemplo diario a las 04:00, conservando 14 dias; ajusta las rutas):

```cron
0 4 * * * docker exec evo_db sh -c 'mysqldump -uroot -p"$MYSQL_ROOT_PASSWORD" --single-transaction pes6' | gzip > /var/backups/pes6-$(date +\%F).sql.gz && find /var/backups -name 'pes6-*.sql.gz' -mtime +14 -delete
```

Copia los respaldos **fuera del VPS** (otro servidor o almacenamiento de objetos). Tambien
puedes respaldar el volumen `db_data`, pero el volcado SQL es la via soportada aqui.

### Restaurar

```bash
docker compose -f docker-compose.vps.yaml stop sixserver evo-next web
zcat ~/backups/pes6-<fecha>.sql.gz | docker exec -i evo_db sh -c 'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" pes6'
docker compose -f docker-compose.vps.yaml start sixserver evo-next web
```

El volcado trae `DROP TABLE IF EXISTS` por tabla, asi que restaura sobre la base existente.
Probar la restauracion en una base distinta antes de necesitarla es lo recomendable.

## Logs

```bash
docker logs -f evo_next
docker logs --tail 100 evo_sixserver
docker logs --tail 50 evo_stun
docker logs --tail 50 evo_db
```

- `evo_next`: nivel configurable con `RUST_LOG`. Los errores 5xx quedan como `ERROR ...
  response failed`.
- Sixserver escribe tambien en el volumen `sixserver_logs`
  (`/var/log/sixserver/sixserver.log`, rotacion diaria):
  `docker exec evo_sixserver ls /var/log/sixserver`.
- Docker no limita el tamano de los logs por defecto: configura `log-opts` (`max-size`,
  `max-file`) en `/etc/docker/daemon.json` si el disco es pequeno (No verificado en este VPS).

## Reiniciar servicios

```bash
docker compose -f docker-compose.vps.yaml restart evo-next
docker compose -f docker-compose.vps.yaml restart evo-stun
docker compose -f docker-compose.vps.yaml restart sixserver   # desconecta a los jugadores
```

Tras editar `Sixserver/etc/conf/*.yaml` hay que reiniciar `sixserver` (el directorio esta
montado, pero se lee al arrancar). Tras cambiar `.env` hay que **recrear** el contenedor:
`docker compose -f docker-compose.vps.yaml up -d evo-next` (un `restart` no relee variables).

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
docker exec evo_db mysqladmin ping -uroot -p"<ROOT_PASS>"
```

- `/api/health` responde 503 "database unavailable" si MySQL no responde.
- `GET /api/server/status` (requiere sesion iniciada) devuelve los jugadores en linea,
  aproximado.
- STUN desde otra maquina: ver [troubleshooting.md](troubleshooting.md#stun-no-responde).
- Solo `db` tiene `healthcheck`; los demas servicios no lo tienen definido en el compose.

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

- `docker system df` muestra el uso; `docker image prune` elimina imagenes antiguas tras
  varias actualizaciones.
- **No** ejecutes `docker compose down -v` ni `docker volume rm`: borran la base de datos.
  `docker compose down` (sin `-v`) conserva los volumenes.
- El logo del sitio vive en la base de datos (`evo_branding`, maximo 1 MB), no en un volumen.
