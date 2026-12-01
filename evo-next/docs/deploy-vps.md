# Despliegue en un VPS (Debian/Ubuntu + Docker + CloudPanel)

Guia para dejar evo-next, Sixserver y STUN funcionando desde cero con
`docker-compose.vps.yaml`. CloudPanel actua como proxy inverso con Let's Encrypt **solo para la
web**: los puertos de Sixserver y STUN son TCP/UDP crudo y **no** pasan por el proxy.

Convenciones: `<IP_DEL_VPS>` es la IP publica del servidor, `<DOMINIO>` el dominio de la web
(por ejemplo `pes6.ejemplo.com`), y los valores entre `<...>` los generas tu.

Los pasos marcados **No verificado** dependen del VPS real o de la interfaz de CloudPanel y no
pudieron probarse al redactar esta guia. Todo lo demas se contrasto contra el repositorio; los
comandos de compilacion y arranque de `evo-next` y `evo-stun` se probaron con Docker local.

## 1. Requisitos previos

- VPS Debian 12 / Ubuntu 22.04 o superior, arquitectura x86_64 (los servicios `db`, `web` y
  `phpmyadmin` fuerzan `platform: linux/amd64`). Memoria sugerida: 2 GB o mas, porque compilar
  Rust consume memoria (No verificado el minimo exacto).
- Docker Engine y el plugin Compose v2 (`docker compose`, no `docker-compose`):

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
publicados. Por eso el compose VPS publica la web, phpMyAdmin y la web legacy solo en
`127.0.0.1`. No cambies esos `127.0.0.1:` a `0.0.0.0`.

## 3. Clonar el repositorio

El compose VPS tiene rutas **absolutas** en tres servicios (ver siguiente seccion), asi que
conviene decidir la ruta antes de clonar. Por defecto el archivo asume
`/home/bucketcode-pes6/evo-league-master/evo-league-master`.

```bash
sudo mkdir -p /home/bucketcode-pes6/evo-league-master
cd /home/bucketcode-pes6/evo-league-master
git clone https://github.com/buseche/evo-league.git evo-league-master
cd evo-league-master
git checkout <rama-o-tag-a-desplegar>
```

Si prefieres otra ruta, clona alli y edita las rutas como se indica abajo.

## 4. Rutas absolutas del compose VPS

`docker-compose.vps.yaml` fija estas rutas del servidor original (usuario `bucketcode-pes6`):

| Servicio | Clave | Valor en el archivo |
|---|---|---|
| `web` | `build.context` | `/home/bucketcode-pes6/evo-league-master/evo-league-master/docker` |
| `web` | `volumes` | `/home/bucketcode-pes6/htdocs/pes6.bucketcode.net:/var/www/html` y `.../evo-league-master/evo-league-master/cron:/var/www/cron` |
| `sixserver` | `build.context` | `/home/bucketcode-pes6/evo-league-master/evo-league-master/Sixserver` |
| `sixserver` | `volumes` | `/home/bucketcode-pes6/evo-league-master/evo-league-master/Sixserver/etc/conf:/opt/sixserver/etc/conf` |

`evo-stun` y `evo-next` usan rutas relativas (`./evo-next/stun`, `./evo-next`).

Consecuencias:

- Si clonas en otra ruta y no editas el archivo, Docker construye `sixserver` con el codigo de
  la ruta absoluta (que puede no existir o ser una copia **sin** el parche de lobbies
  `lobbies_db.py`) mientras que `evo-next` se construye desde tu clon. Sustituye el prefijo
  `/home/bucketcode-pes6/evo-league-master/evo-league-master` por tu ruta de clon en las
  lineas de `sixserver` (context y volumen `etc/conf`).
- El servicio `web` (PHP legacy) monta ademas
  `/home/bucketcode-pes6/htdocs/pes6.bucketcode.net` como `/var/www/html`: ese directorio es
  el docroot del sitio PHP en el servidor original. Si no vas a usar el sitio legacy, puedes
  no levantarlo (ver seccion 10, comando sin `web`).

## 5. Generar secretos

Genera valores aleatorios fuertes (hexadecimal, sin caracteres que haya que escapar en una URL
ni en YAML):

```bash
openssl rand -hex 24   # contrasena root de MySQL
openssl rand -hex 24   # contrasena del usuario pes6 de MySQL
openssl rand -hex 24   # AdminPassword de Sixserver
```

Guardalos en un gestor de contrasenas. No los pegues en el chat ni los subas al repositorio.

## 6. Contrasenas de la base de datos (docker-compose.vps.yaml)

El servicio `db` **no** lee variables de entorno: las contrasenas estan escritas en el
archivo y hay que editarlas. Valores originales a sustituir:

| Valor original | Donde aparece | Sustituir por |
|---|---|---|
| `CHANGE_THIS_ROOT_PASS` | `MYSQL_ROOT_PASSWORD` **y** en el `healthcheck` (`-pCHANGE_THIS_ROOT_PASS`) | contrasena root generada |
| `LATAMeSportsPES6` | `MYSQL_PASSWORD` | contrasena del usuario `pes6` generada |

```bash
# desde la raiz del repositorio; sed reemplaza todas las apariciones
sed -i 's/CHANGE_THIS_ROOT_PASS/<ROOT_PASS>/g; s/LATAMeSportsPES6/<PES6_PASS>/' docker-compose.vps.yaml
grep -n 'ROOT_PASS\|MYSQL_PASSWORD' docker-compose.vps.yaml
```

Importante:

- No commitees este archivo con las contrasenas reales. Trabaja sobre una copia local o usa
  `git update-index --skip-worktree docker-compose.vps.yaml` (No verificado en tu flujo de trabajo).
- Base de datos: `pes6`, usuario: `pes6` (`MYSQL_DATABASE`, `MYSQL_USER`). Debe coincidir con
  la configuracion de Sixserver (seccion 7) y con `EVO_NEXT_DATABASE_URL` (seccion 8).
- **MySQL 5.7 es obligatorio.** Con MySQL 8, Sixserver falla porque `rank` es palabra
  reservada (se usa como nombre de columna sin entrecomillar en
  `Sixserver/lib/fiveserver/data6.py`, por ejemplo `sp.rank`). No cambies la imagen
  `mysql:5.7`.

## 7. Configurar Sixserver

Los archivos estan en `Sixserver/etc/conf/` y se montan en el contenedor como
`/opt/sixserver/etc/conf` (editables sin reconstruir la imagen; reinicia el contenedor para
aplicar cambios).

### `sixserver.yaml`

Valores del repositorio vs. valores que necesitas en el VPS:

| Clave | En el repositorio | En el VPS |
|---|---|---|
| `ServerIP` | `auto` (detecta la IP via `IpDetectUri`, `http://mapote.com/cgi-bin/ip.py`) | `<IP_DEL_VPS>` explicita; la deteccion automatica depende de un sitio externo |
| `DB.name` | `evo` | `pes6` (el `MYSQL_DATABASE` del compose VPS) |
| `DB.user` | `changeme` | `pes6` |
| `DB.password` | `changeme` | `<PES6_PASS>` |
| `DB.readServers` / `writeServers` | `[db]` | `[db]` (sin cambios) |

```yaml
ServerIP: <IP_DEL_VPS>
DB:
    name: pes6
    user: pes6
    password: <PES6_PASS>
    readServers: [db]
    writeServers: [db]
```

La lista `Lobbies:` del YAML solo se usa como respaldo si la tabla `evo_lobbies` esta vacia o
no existe (ver [configuration.md](configuration.md)).

### `admin6.yaml`

| Clave | En el repositorio | En el VPS |
|---|---|---|
| `AdminPort` | `8191` | sin cambios (**no publicar**) |
| `AdminUser` | `admin` | `admin` (o el que elijas; debe coincidir con `SIXSERVER_ADMIN_USER`) |
| `AdminPassword` | `yourpassword` | `<ADMIN_PASS>`. **Nunca dejar `yourpassword`.** |

```bash
sed -i 's/^AdminPassword:.*/AdminPassword: <ADMIN_PASS>/' Sixserver/etc/conf/admin6.yaml
grep -n 'AdminPassword' Sixserver/etc/conf/admin6.yaml
```

Estos archivos viven dentro del repositorio: no los subas con las credenciales reales.

## 8. Variables de entorno (`.env`)

`docker-compose.vps.yaml` pide o admite exactamente estas variables (compose lee un archivo
`.env` en el directorio del proyecto):

| Variable | Obligatoria | Uso |
|---|---|---|
| `STUN_PUBLIC_IP` | Si (`${STUN_PUBLIC_IP:?...}`) | IPv4 publica que `evo-stun` anuncia: `<IP_DEL_VPS>` |
| `EVO_NEXT_DATABASE_URL` | Si (`${EVO_NEXT_DATABASE_URL:?...}`) | URL de MySQL para `evo-next`; se pasa como `DATABASE_URL` |
| `SIXSERVER_ADMIN_URL` | No (vacio por defecto) | `https://sixserver:8191` |
| `SIXSERVER_ADMIN_USER` | No | `AdminUser` de `admin6.yaml` |
| `SIXSERVER_ADMIN_PASSWORD` | No | `AdminPassword` de `admin6.yaml` |
| `SIXSERVER_ADMIN_TLS_INSECURE` | No (`false`) | `true` para el certificado autofirmado de Sixserver |

Las tres `SIXSERVER_ADMIN_*` (URL, USER, PASSWORD) deben estar definidas **juntas**; si falta
alguna, el reinicio desde el panel queda deshabilitado (el servidor responde 501).

```bash
umask 077
cat > .env <<ENV
STUN_PUBLIC_IP=<IP_DEL_VPS>
EVO_NEXT_DATABASE_URL=mysql://pes6:<PES6_PASS>@db:3306/pes6
SIXSERVER_ADMIN_URL=https://sixserver:8191
SIXSERVER_ADMIN_USER=admin
SIXSERVER_ADMIN_PASSWORD=<ADMIN_PASS>
SIXSERVER_ADMIN_TLS_INSECURE=true
ENV
ls -l .env   # debe ser -rw------- (600)
```

Notas:

- El host de la URL es `db` (nombre del servicio en la red `evo_net`), puerto 3306.
- Si la contrasena tuviera caracteres especiales (`@`, `/`, `:`, `#`), hay que codificarla en
  la URL; con `openssl rand -hex` no hace falta.
- `SIXSERVER_ADMIN_TLS_INSECURE=true` es aceptable **solo** porque el trafico va por la red
  privada de compose hacia `sixserver:8191`. La clave TLS de `Sixserver/etc/keys` es publica y
  esta expirada.
- El `.gitignore` del repositorio **no** excluye `.env`: no lo agregues con `git add`.
- `COOKIE_SECURE` no se pasa en el compose VPS, asi que vale `true` por defecto: la sesion
  solo funciona sobre HTTPS (el proxy de CloudPanel). Probar la web por `http://` directo
  no mantendra la sesion.
- Para cambiar `AUTO_APPROVE`, `SESSION_TTL_HOURS` o `LINKER_INTERVAL_SECS` hay que agregarlas
  al bloque `environment` de `evo-next` en el compose (ver [configuration.md](configuration.md)).

Comprobar que el compose es valido (no imprime nada si esta bien):

```bash
docker compose -f docker-compose.vps.yaml config -q
```

## 9. Base de datos: esquema inicial

El compose VPS **no** monta `setup/` en `docker-entrypoint-initdb.d`, asi que el esquema legacy
se carga a mano la primera vez. `setup/dbinit.sql` no incluye `CREATE DATABASE` ni `USE`:
indica la base de datos en el comando.

```bash
docker compose -f docker-compose.vps.yaml up -d db
# esperar a "healthy":
docker compose -f docker-compose.vps.yaml ps db

docker exec -i evo_db mysql -uroot -p'<ROOT_PASS>' pes6 < setup/dbinit.sql
docker exec evo_db mysql -uroot -p'<ROOT_PASS>' pes6 -e 'SHOW TABLES' | head
```

Las migraciones de `evo-next` (`evo-next/backend/migrations/0001` a `0005`, tablas `evo_*`) se
aplican **solas** al arrancar el contenedor `evo-next`; no hay que ejecutarlas a mano. Solo
avanzan (no hay migraciones de vuelta atras).

`dbinit.sql` inserta una cuenta legacy `Admin` (player 1, tambien en `weblm_admin`) cuya
contrasena se desconoce: no la uses; crea tu propia cuenta (seccion 12).

## 10. Construir y levantar

```bash
docker compose -f docker-compose.vps.yaml up -d --build
docker compose -f docker-compose.vps.yaml ps
```

La primera compilacion de Rust (imagenes `evo-next` y `evo-stun`) tarda varios minutos.

Si no vas a usar el sitio PHP legacy (`web`) ni phpMyAdmin:

```bash
docker compose -f docker-compose.vps.yaml up -d --build db sixserver evo-stun evo-next
```

Verificar arranque:

```bash
docker logs evo_next --tail 20      # debe mostrar "listening on 0.0.0.0:8090"
docker logs evo_stun --tail 5       # "stun listening" en 3478 y 3479
docker logs evo_sixserver --tail 30
curl -s http://127.0.0.1:8083/api/health
```

La ultima orden devuelve `{"ok":true,"data":{"db":true,"status":"ok"}}` (comprobado con la imagen real).

## 11. Proxy inverso en CloudPanel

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

## 12. Primera cuenta de administrador

1. Abre `https://<DOMINIO>/register` y crea tu cuenta. Necesitas el **serial de PES6** (20
   caracteres alfanumericos) porque el registro calcula el `hash6` de Sixserver. Usuario:
   1-20 caracteres (letras, digitos, `_`, `.`, `-`). La contrasena es la misma que escribiras
   en PES6 como `Usuario-Contrasena`. Con `AUTO_APPROVE` por defecto (`true`) la cuenta queda
   aprobada y con sesion iniciada.
2. Averigua tu `player_id`:

   ```bash
   docker exec evo_db mysql -uroot -p'<ROOT_PASS>' pes6 \
     -e "SELECT player_id, name FROM weblm_players WHERE name = '<TU_USUARIO>'"
   ```

3. Concede el rol (`admin_full = 'yes'` es lo que `evo-next` comprueba; `admin_ban` y
   `mod_full` quedan por defecto en `no`):

   ```bash
   docker exec evo_db mysql -uroot -p'<ROOT_PASS>' pes6 \
     -e "INSERT INTO weblm_admin (player_id, admin_full) VALUES (<PLAYER_ID>, 'yes')"
   ```

4. Cierra sesion y vuelve a entrar: aparece el menu de administracion.

## 13. Archivo hosts de los jugadores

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

## 14. Lista de comprobacion del primer arranque

- [ ] `curl -s http://127.0.0.1:8083/api/health` responde `ok` y la web carga por HTTPS.
- [ ] Puedes iniciar sesion con tu cuenta y ves el menu de administracion.
- [ ] Importa un parche (Administracion > Parches) con el option file; ver
      [admin-guide.md](admin-guide.md).
- [ ] Administracion > Lobbies: usa "Importar lobbies actuales" (si la lista esta vacia
      y Sixserver los reporto) o crea los tuyos, y pulsa "Aplicar cambios (reiniciar servidor)". El reinicio desconecta a todos.
- [ ] Tras el reinicio, `docker logs evo_sixserver --tail 50` no muestra errores y la lista
      activa coincide con la configurada.
- [ ] Crea un torneo de prueba y sortealo.
- [ ] Desde un PC con el `hosts` modificado, PES6 conecta, hace login y ve los lobbies.
      (No verificado; requiere el cliente real.)
- [ ] STUN responde desde fuera del VPS (ver
      [troubleshooting.md](troubleshooting.md#stun-no-responde)).
- [ ] Haz un primer respaldo (ver [operations.md](operations.md#respaldos)).

## 15. Endurecimiento posterior a la instalacion

- [ ] `AdminPassword` de `admin6.yaml` distinto de `yourpassword`; la misma contrasena en
      `SIXSERVER_ADMIN_PASSWORD`.
- [ ] Contrasenas de MySQL sustituidas (`CHANGE_THIS_ROOT_PASS`, `LATAMeSportsPES6`).
- [ ] `ss -tlnp` / `docker ps` confirman que 8191, 8190 y 3306 no estan publicados.
- [ ] phpMyAdmin (127.0.0.1:8082) no expuesto sin autenticacion adicional; usa un tunel SSH
      (`ssh -L 8082:127.0.0.1:8082 usuario@<IP_DEL_VPS>`).
- [ ] `.env` con permisos 600 y fuera del control de versiones; el compose editado no
      commiteado.
- [ ] Firewall activo solo con los puertos de la seccion 2.
- [ ] Respaldo automatico de la base de datos programado (cron) y restauracion probada.
- [ ] Docker configurado para arrancar con el sistema (`systemctl enable docker`); los
      contenedores usan `restart: unless-stopped`.
- [ ] Actualizaciones del sistema operativo y renovacion de Let's Encrypt activas
      (CloudPanel la renueva solo, No verificado).
