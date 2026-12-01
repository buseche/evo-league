# evo-next: documentacion

Esta documentacion vive junto al codigo en `evo-next/docs/` y se versiona con el. Los mismos
archivos Markdown se pueden copiar tal cual a la wiki de GitHub del repositorio.

| Documento | Contenido |
|---|---|
| [deploy-vps.md](deploy-vps.md) | Despliegue paso a paso en un VPS Debian/Ubuntu con Docker y CloudPanel, incluido el asistente de primera configuracion |
| [configuration.md](configuration.md) | Referencia de variables de entorno y claves YAML de Sixserver |
| [operations.md](operations.md) | Actualizar, respaldar, logs, rollback, reinicio de lobbies, expiracion de baneos y retencion de la auditoria |
| [admin-guide.md](admin-guide.md) | Guia del administrador: roles y permisos, miembros (aprobar, banear), auditoria, torneos, parches, lobbies, marca y entorno de desarrollo local |
| [troubleshooting.md](troubleshooting.md) | Sintomas frecuentes y su solucion |

Otros documentos relacionados: [`../DEV.md`](../DEV.md) (desarrollo local),
[`../stun/README.md`](../stun/README.md) (responder STUN), [`../../CHANGELOG.md`](../../CHANGELOG.md).

## Que es evo-next

Reescritura de la web de evo-League: backend Rust (Axum + sqlx) y frontend Vue 3 con
AdminLTE, servidos por un unico binario/contenedor. **No reemplaza** al sitio PHP legacy ni a
Sixserver: conviven sobre la misma base de datos MySQL. `evo-next` reutiliza las tablas legacy
(`weblm_players`, `weblm_admin`, `six_*`) y crea las suyas con prefijo `evo_` al arrancar.

## Servicios

Los nombres corresponden a `docker-compose.vps.yaml` (VPS) y, salvo diferencias indicadas, a
`docker-compose.yaml` (local).

| Servicio compose | Funcion |
|---|---|
| `db` | MySQL 5.7. Sin puertos publicados. |
| `sixserver` | Servidor online de PES6 (Python 2.7 / Twisted). |
| `evo-stun` | Responder STUN que imita a `stun.pes6.es`. |
| `evo-next` | API Rust + SPA Vue (esta web). |
| `web` | Sitio PHP 5.5 legacy, en el VPS **solo como ejecutor de cron** (sin puertos). |
| `phpmyadmin` | Administracion de la base de datos. Opcional en el VPS (`--profile tools`). |

En el VPS los contenedores no llevan nombre fijo; usa `docker compose exec|logs <servicio>`.

## Puertos

| Puerto | Proto | Servicio | Exposicion en VPS |
|---|---|---|---|
| 10881 | TCP | sixserver (juego PES6) | Publico (el puerto del host es configurable en `.env`; los clientes usan el del contenedor) |
| 20200 | TCP | sixserver mainService | Publico |
| 20201 | TCP | sixserver networkMenuService | Publico |
| 20202 | TCP | sixserver loginService PES6 | Publico |
| 20203 | TCP | sixserver loginService WE2007 | Publico |
| 3478, 3479 | UDP | evo-stun | Publico |
| 8083 -> 8090 | TCP | evo-next | Solo `127.0.0.1:8083` (`EVO_NEXT_BIND`); se expone via proxy inverso con TLS |
| 80 | TCP | web legacy (Apache) | Interno (no publicado) |
| 8082 -> 80 | TCP | phpMyAdmin (opcional) | Solo `127.0.0.1:8082` (`PHPMYADMIN_BIND`) y solo con `--profile tools`; tunel SSH o proxy con acceso restringido |
| 8190 | TCP | sixserver interfaz web | Interno (no publicado) |
| 8191 | TCP | sixserver API de administracion (HTTPS autofirmado) | Interno. **Nunca publicar.** |
| 3306 | TCP | MySQL | Interno. **Nunca publicar.** |

En `docker-compose.yaml` (local) `evo-next` se publica en `8090:8090`, la web legacy en el 80
y phpMyAdmin en el 8080.

## Como se hablan las piezas

```
  Jugadores (PES6)                          Navegador
     |  hosts file                             |  HTTPS 443
     |                                         v
     |  TCP 10881, 20200-20203         +---------------+
     +-------------------------------> |  CloudPanel   |  (Nginx + Let's Encrypt)
     |  UDP 3478-3479                  +-------+-------+
     v                                         | HTTP 127.0.0.1:8083
 +-----------+   +-----------+                 v
 | sixserver |   | evo-stun  |         +---------------+
 |  (Python) |   |  (Rust)   |         |   evo-next    |  API + SPA (puerto 8090)
 +-----+-----+   +-----------+         +---+-------+---+
       |  SQL                              |       |
       |      +-----------+   SQL          |       |  HTTPS POST /restart
       +----> |    db     | <--------------+       |  (red evo_net, puerto 8191)
              | MySQL 5.7 |                        |
              +-----------+ <--- web (PHP legacy)  |
                                                   v
                                          sixserver (API de admin)
```

- `sixserver` y `evo-next` leen y escriben en la misma base de datos. `evo-next` lee
  `six_stats` (jugadores en linea) y los partidos 1v1 terminados para los torneos.
- Los lobbies se editan en `evo-next` (tabla `evo_lobbies`). Sixserver los lee **solo al
  arrancar** y registra lo que corre en `evo_lobbies_active`. Aplicar cambios implica un
  reinicio de Sixserver, que `evo-next` pide a la API de administracion y que Docker completa
  gracias a `restart: unless-stopped`.
- Los jugadores no pasan por el proxy: Sixserver y STUN usan TCP/UDP crudo. El proxy inverso
  solo sirve la web.
- Los clientes de PES6 resuelven el servidor mediante el archivo `hosts` (ver
  [deploy-vps.md](deploy-vps.md#11-archivo-hosts-de-los-jugadores)).
