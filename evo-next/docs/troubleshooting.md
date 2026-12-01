# Solucion de problemas

Los mensajes de error de la API son JSON tipo RFC 7807 (`detail`, `status`, `title`). Los
`detail` citados abajo salen del codigo de `evo-next/backend/src`. Para cada caso, primero mira
`docker logs --tail 50 evo_next`.

## No puedo iniciar sesion

| Respuesta | `detail` | Causa y solucion |
|---|---|---|
| 401 | `invalid credentials` | Usuario o contrasena incorrectos. El login compara con el hash bcrypt de `weblm_players.pwd`. Tras varios fallos se bloquea temporalmente (429 `too many failed attempts, try again later`; el contador esta en memoria y se reinicia al reiniciar `evo_next`). |
| 403 | `account pending approval` | `AUTO_APPROVE=false` y la cuenta no esta aprobada. Aprobar: `UPDATE weblm_players SET approved='yes' WHERE name='<usuario>';` |
| 403 | `account is banned` | Hay un baneo activo en `weblm_playerstatus` (`type='B'`, `active='Y'`, permanente o con `expireDate` futura). Revisar esa tabla con phpMyAdmin. |
| 200 pero la sesion no se mantiene | (ninguno) | Cookie `Secure` sobre HTTP: con `COOKIE_SECURE=true` (por defecto) el navegador descarta la cookie si entras por `http://`. Accede por HTTPS (proxy de CloudPanel) o, solo para pruebas locales, `COOKIE_SECURE=false`. |
| 415 | `Content-Type must be application/json` | Un cliente HTTP externo no envia la cabecera JSON. |

Un usuario recien registrado tambien puede recibir 409 `name is already registered` (el nombre
es unico sin distinguir mayusculas) o `this serial is already registered for that name`.

## 403 en pantallas de administracion

`administrator access required`: falta la fila en `weblm_admin` con `admin_full = 'yes'`. Ver
[deploy-vps.md](deploy-vps.md#12-primera-cuenta-de-administrador). Cierra sesion y vuelve a
entrar tras insertarla.

## "game server admin API unreachable" (502)

Al aplicar lobbies, `POST /api/admin/server/restart` responde 502
`game server admin API unreachable`. El mismo mensaje cubre **cualquier** fallo hacia
Sixserver: conexion, DNS, TLS, timeout (3 s conexion / 5 s total) y tambien una respuesta no 2xx
(por ejemplo 401). El detalle real esta solo en el log de `evo_next`
(`game server restart failed` / `sixserver admin request failed`).

Causas frecuentes:

1. `sixserver` no esta corriendo: `docker compose -f docker-compose.vps.yaml ps` y
   `docker logs evo_sixserver`.
2. `SIXSERVER_ADMIN_URL` mal escrita. Debe usar el nombre del servicio, no `localhost`:
   `https://sixserver:8191` (el puerto 8191 no esta publicado, solo existe en `evo_net`).
3. Contrasena o usuario distintos de `admin6.yaml` (`AdminUser` / `AdminPassword`): Sixserver
   responde 401 y la web lo muestra como 502. Comparar `.env` con `admin6.yaml` (y recrear
   `evo-next` si cambiaste `.env`).
4. TLS: el certificado de Sixserver es autofirmado; ver abajo.
5. `evo-next` y `sixserver` no comparten red (solo si cambiaste el compose; ambos deben estar en
   `evo_net`).

Prueba desde dentro de la red (no verificado en el VPS real; usa `-k` por el certificado
autofirmado). Si la imagen de `evo-next` no incluye `curl`, usa otro contenedor en `evo_net`:

```bash
docker run --rm --network <proyecto>_evo_net curlimages/curl -sk -o /dev/null -w '%{http_code}\n' https://sixserver:8191/
```

El nombre de la red lo da `docker network ls` (prefijo del directorio del proyecto).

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

1. Contenedor arriba y puertos enlazados: `docker logs evo_stun` debe mostrar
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

Sintoma: `evo_next` se reinicia en bucle; `docker logs evo_next` muestra `fatal: ...` con un
error de migracion o de conexion.

- **No conecta:** `DATABASE_URL` incorrecta (host debe ser `db`, no `localhost`; contrasena con
  caracteres especiales sin codificar; usuario/base distintos de `pes6`). Probar:
  `docker exec evo_db mysql -upes6 -p'<PES6_PASS>' pes6 -e 'select 1'`.
- **MySQL aun no listo:** el compose espera al `healthcheck` de `db`; si lo cambiaste, reinicia
  `evo-next`.
- **Esquema legacy no cargado:** `setup/dbinit.sql` no se importo (el compose VPS no lo hace
  solo). Ver [deploy-vps.md](deploy-vps.md#9-base-de-datos-esquema-inicial).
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

Si el proxy de CloudPanel rechaza la subida antes de llegar a `evo_next` (413 de Nginx con el
HTML del proxy), aumenta `client_max_body_size` del sitio a 5 MB o mas (No verificado en
CloudPanel).

## Logo rechazado

`logo must be a PNG, JPEG, GIF or WebP`: el contenido no es una de esas imagenes (los SVG se
rechazan siempre). Tambien falla si pesa mas de 1 MB.

## Se queda en "Reiniciando servidor..."

La pantalla de lobbies espera hasta 90 s (30 consultas cada 3 s) a que `evo_lobbies_active`
coincida con `evo_lobbies`. Luego muestra "El servidor no respondio con la nueva configuracion
en 90 segundos". Causas:

1. Sixserver **no volvio**: `docker logs evo_sixserver --tail 100` y `docker ps`. Si el
   contenedor esta detenido, `docker compose -f docker-compose.vps.yaml up -d sixserver`.
   Revisa la politica de reinicio: el servicio debe tener `restart: unless-stopped` (lo trae
   el compose); si lo arrancaste con otro `docker run` sin `--restart`, Docker no lo
   levanta y la web espera para siempre.
2. Sixserver volvio pero **fallo al leer la base de datos** y uso el YAML: busca en su log
   `Lobbies: using N lobbies from yaml` en lugar de `from db`. Revisa las credenciales `DB:`
   de `sixserver.yaml` y que existan las tablas `evo_lobbies` (las crea `evo-next` al migrar).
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
otro partido y posterior al instante de referencia; en eliminatoria los empates se ignoran.
Mientras tanto se puede cargar el resultado a mano. `docker logs evo_next` registra los fallos
por partido.
