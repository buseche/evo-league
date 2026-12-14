# Guia del administrador

Lo que cada cuenta ve en el menu de administracion y lo que la API le deja hacer depende de sus
**permisos**, que salen de sus **roles** (ver [Roles y permisos](#roles-y-permisos)). Las
pantallas estan en `/admin/tournaments`, `/admin/patches`, `/admin/lobbies`, `/admin/branding`,
`/admin/members`, `/admin/roles` y `/admin/audit`. Una cuenta sin el permiso necesario recibe 403
`missing permission <clave>` en la API y la SPA la devuelve a `/`. La primera cuenta
administradora se crea con el asistente de configuracion ([deploy-vps.md](deploy-vps.md#10-primera-cuenta-de-administrador-asistente-de-configuracion)).

## Roles y permisos

Los roles estan definidos en el codigo del backend (`evo-next/backend/src/auth/roles.rs`): son
tres, fijos, y no se pueden crear ni editar desde la web. Cada rol concede un conjunto fijo de
permisos; los permisos efectivos de una cuenta son la union de los de todos sus roles mas lo que
concedan las banderas legacy.

| Permiso | Administrador (`admin`) | Moderador (`moderator`) | Organizador de torneos (`organizer`) |
|---|---|---|---|
| `tournaments.manage` | si | no | si |
| `patches.manage` | si | no | si |
| `lobbies.manage` | si | no | no |
| `server.restart` | si | no | no |
| `branding.manage` | si | no | no |
| `players.approve` | si | si | no |
| `players.ban` | si | si | no |
| `roles.manage` | si | no | no |
| `guide.manage` | si | no | no |

Que habilita cada permiso en la interfaz (entradas del menu lateral):

| Permiso | Habilita |
|---|---|
| `tournaments.manage` | Gestionar torneos (`/admin/tournaments`, crear y gestionar torneos) |
| `patches.manage` | Parches (`/admin/patches`) |
| `lobbies.manage` | Lobbies (`/admin/lobbies`: crear, editar, reordenar, borrar, importar, aplicar) |
| `server.restart` | Boton de reinicio del servidor de juego dentro de Lobbies (`POST /api/admin/server/restart`); `lobbies.manage` por si solo no lo permite |
| `branding.manage` | Marca (`/admin/branding`) |
| `players.approve` | Miembros: pestanas con pendientes, aprobar y rechazar; insignia con el numero de pendientes en el menu |
| `players.ban` | Miembros: banear, desbanear, advertir e Historial de cada miembro |
| `roles.manage` | Roles (`/admin/roles`) y Auditoria (`/admin/audit`) |
| `guide.manage` | Guia (`/admin/guide`: editor de la pagina Como jugar y subida de imagenes) |

La entrada Miembros aparece con `players.approve` **o** `players.ban`; cada boton exige su propio
permiso. Un moderador con solo `players.ban` (por la bandera legacy) ve la lista pero no los botones
de aprobar y rechazar.

### Asignar roles

1. Entra con una cuenta con `roles.manage` (rol `admin`) y abre Roles (`/admin/roles`). La tabla
   "Permisos por rol" resume la matriz anterior.
2. "Asignacion de roles" lista las cuentas que ya tienen algun rol o bandera legacy. Para dar un
   rol a alguien sin ninguno, buscalo por nombre (la busqueda solo encuentra cuentas aprobadas).
3. Marca los roles de la fila y pulsa "Guardar". Se reemplaza el conjunto de roles de esa cuenta
   (quitar todos los roles es valido) y queda una entrada `role.assign` en la auditoria.
4. La persona afectada debe cerrar sesion y volver a entrar para que su menu cambie en la SPA
   (No verificado si el menu se actualiza sin recargar; el servidor aplica los permisos nuevos
   en la siguiente peticion porque los resuelve en cada una).

Restricciones:

- Un administrador **no puede cambiar sus propios roles** (409 `cannot change your own roles`;
  la fila propia aparece bloqueada).
- No se puede quitar el rol `admin` al **ultimo administrador** (409 `cannot remove the last
  administrator`). El recuento incluye solo cuentas aprobadas y cuenta tambien a quienes son
  administradores por la bandera legacy.
- Las claves de rol desconocidas se rechazan con 422 `unknown role key`.

### Banderas legacy de `weblm_admin`

La tabla legacy `weblm_admin` se lee en cada peticion y **no se modifica desde la web**:

| Bandera (`= 'yes'`) | Efecto en evo-next |
|---|---|
| `admin_full` | Equivale al rol `admin` |
| `mod_full` | Equivale al rol `moderator` |
| `admin_ban` | Concede solo el permiso `players.ban`; no es un rol |

En la pantalla Roles aparecen como etiquetas grises ("implicitos") junto a los roles asignados y
no se pueden quitar desde ahi: para retirarlas hay que editar `weblm_admin` en la base de datos.

## Miembros

Menu Miembros (`/admin/members`, API `/api/admin/members`). Se necesita `players.approve` o
`players.ban` para ver la lista y los contadores; cada accion exige el suyo.

### Estados

El estado de un miembro se calcula (no se guarda) con esta prioridad:

| Estado | Definicion |
|---|---|
| Baneado | Tiene una fila **activa** de tipo `B` en `weblm_playerstatus` (`active = 'Y'`) que no ha vencido (`expireDate = 0` o futura) |
| Rechazado | No esta baneado y `weblm_players.rejected = 1` |
| Pendiente | No esta baneado ni rechazado y `approved` no es `'yes'` |
| Activo | El resto (`approved = 'yes'`) |

Un baneo vigente gana sobre un rechazo, y un rechazo gana sobre pendiente. La lista admite filtro
por estado (pendientes, activos, baneados, rechazados, todos), busqueda por nombre y paginacion
("Cargar mas").

### Flujo de aprobacion

1. Con `AUTO_APPROVE=false` las cuentas nuevas quedan pendientes (ver
   [configuration.md](configuration.md)). Con el valor por defecto (`true`) no pasan por aqui.
2. **Aprobar** deja `approved = 'yes'`, `rejected = 0` y borra el motivo de rechazo. Tambien
   sirve para reabrir una cuenta rechazada. Aprobar a un miembro baneado da 409 `member is
   banned`.
3. **Rechazar** solo es posible sobre un miembro pendiente (409 `member is not pending`) y exige un
   motivo de 1 a 50 caracteres. El miembro ve ese motivo al intentar entrar (`registration
   rejected: <motivo>`).

### Banear, desbanear y advertir

- **Banear** (solo desde la pestana o fila de un miembro activo en la interfaz): motivo de 1 a 100
  caracteres, duracion opcional en dias (entero de 1 a 3650; sin duracion el baneo es
  permanente) y enlace opcional al foro (URL `http://` o `https://` de hasta 200 caracteres).
  El servidor inserta una fila `B` activa en `weblm_playerstatus`, pone `approved = 'no'`
  en `weblm_players` (porque eso es lo que Sixserver comprueba al iniciar sesion) y **borra
  las sesiones web** del jugador, que queda desconectado de la web de inmediato. Si un intento
  anterior se interrumpio a medias (ban registrado pero `approved` aun en `'yes'`), repetir la accion lo
  completa.
- **Desbanear** cierra todas las filas `B` activas del miembro y devuelve `approved = 'yes'`,
  salvo que `rejected = 1`. Da 409 `member is not banned` si no hay baneo vigente.
- **Advertir** (miembros activos o baneados): crea una fila `W` en `weblm_playerstatus` con el
  mismo motivo, duracion y enlace opcionales. No cambia el estado ni bloquea nada. Una advertencia con
  duracion se marca como inactiva al vencer (la cierra la tarea descrita en
  [operations.md](operations.md#expiracion-de-baneos)).
- **Historial**: las ultimas 100 sanciones (baneos y advertencias) del miembro, con motivo, enlace,
  fechas y si siguen vigentes. Requiere `players.ban`.
- Los motivos y el enlace rechazan caracteres de 4 bytes (por ejemplo emojis): las tablas legacy
  son `utf8` de 3 bytes (422 `reason contains unsupported characters`).
- Quien actua no puede hacerlo sobre **si mismo** (409 `cannot act on yourself`) ni sobre un
  miembro con permisos que el actor no tiene (403 `insufficient privileges for this member`):
  un moderador no puede aprobar, rechazar, banear ni advertir a un administrador.

**Limitacion importante:** Sixserver solo comprueba `approved = 'yes'` al **iniciar sesion** en
el juego (las consultas de `Sixserver/lib/fiveserver/data6.py` filtran por `approved="yes"`). Un jugador
baneado que ya esta conectado al servidor de juego sigue conectado hasta que se desconecte y
vuelva a entrar (No verificado en un servidor en marcha). La web si cierra su sesion al
instante. Para echarlo ya, hay que reiniciar Sixserver (desconecta a todos; ver
[operations.md](operations.md#aplicar-lobbies-que-ocurre)).

Los baneos creados por el cron legacy `setWordBans.php` (palabras prohibidas) son filas `B` activas y
la web los reconoce, pero ese script no pone `approved = 'no'`: No verificado que Sixserver deje
fuera a esos jugadores por si solo.

## Panel de seguridad

Los administradores (permiso `roles.manage`) ven, encima del contenido de cualquier pantalla del
panel, un banner de seguridad si hay algo que corregir. Lo alimenta `GET /api/admin/security`;
si esa consulta falla, el banner simplemente no aparece. Puede mostrar dos avisos:

- **Cuenta Admin con la contrasena por defecto** (alerta roja): "La cuenta Admin sigue usando
  la contrasena por defecto (changeme). Cualquiera puede entrar como administrador." Aparece
  mientras la cuenta de fabrica `Admin` (player 1, aprobada) siga aceptando `changeme`. Incluye el
  boton **Desactivar cuenta Admin**: pide confirmacion y llama a
  `POST /api/admin/security/disable-default-admin`, que la deja no aprobada (rechazada con el
  motivo "Cuenta por defecto desactivada"), cierra sus sesiones y registra
  `security.default_admin_disabled` en la auditoria.
- **Contrasena de administracion de Sixserver de ejemplo** (aviso amarillo): "La contrasena de
  administracion de Sixserver es la de ejemplo." Sale cuando `SIXSERVER_ADMIN_PASSWORD` es
  `yourpassword`, `CHANGE_ME`, `changeme` o `password`, o tiene menos de 12 caracteres (solo si
  el reinicio desde el panel esta configurado). Genera una con `openssl rand -hex 24`, ponla en
  `.env` y recrea los servicios (ver [deploy-vps.md](deploy-vps.md#5-generar-secretos)).

El boton **se niega a actuar** en dos casos: con 409 `no other administrator` si al desactivar
`Admin` el sistema se quedaria sin otro administrador aprobado (rol `admin` o `admin_full =
'yes'`), para no dejarte sin acceso; y con 409 `default administrator is not active` si la
cuenta ya no esta activa con `changeme`. En el primer caso, crea otro administrador antes (ver
[deploy-vps.md](deploy-vps.md#105-recuperacion-por-sql-acceso-perdido) y
[Asignar roles](#asignar-roles)).

En una instalacion nueva el asistente de configuracion de la primera vez ya desactiva la cuenta
`Admin`, y el banner solo se ve en despliegues anteriores a ese asistente.

## Auditoria

Menu Auditoria (`/admin/audit`, `GET /api/admin/audit`; requiere `roles.manage`). Lista, de la mas
reciente a la mas antigua (50 por pagina), la fecha en UTC, el autor, la accion, el objetivo y el
detalle. Se guarda en la tabla `evo_audit_log` y registra:

| Accion | Cuando | Detalle guardado |
|---|---|---|
| `role.assign` | Un administrador guarda los roles de una cuenta | Claves de los roles resultantes (vacio si no queda ninguno) |
| `member.approve` | Se aprueba un miembro pendiente o rechazado (no se registra si ya estaba activo) | (ninguno) |
| `member.reject` | Se rechaza a un miembro | El motivo |
| `member.ban` | Se banea a un miembro | Motivo y duracion (`; 7d` o `; permanent`), nunca el enlace del foro; `reconciled existing ban` al completar un baneo a medias |
| `member.unban` | Se desbanea a un miembro | (ninguno) |
| `member.warn` | Se advierte a un miembro | Motivo y duracion |
| `member.ban_expired` | La tarea de expiracion restaura a un jugador | (ninguno; sin autor) |
| `server.restart` | Se reinicia el servidor de juego desde Lobbies | (ninguno) |
| `tournament.delete` | Se elimina un torneo (en cualquier estado) | `#id nombre (estado)` |
| `tournament.reset` | Un torneo vuelve a borrador | `#id nombre (estado previo)` |
| `patch.emblems_import` | Se confirma una importacion de emblemas | `patch=ID stored=N failed=M` |
| `patch.emblem_delete` | Se quita el emblema de un equipo | `patch=ID team=INDICE` |
| `setup.complete` | El asistente de configuracion crea el superadministrador (el autor y el objetivo son la cuenta creada) | (ninguno) |
| `setup.default_admin_disabled` | El asistente desactiva la cuenta `Admin` de fabrica (autor: el nuevo administrador; objetivo: player 1) | (ninguno) |
| `security.default_admin_disabled` | Un administrador usa el boton del banner de seguridad | (ninguno) |

El detalle se corta a 500 caracteres. La interfaz traduce las acciones a etiquetas en espanol (por ejemplo `setup.complete` se ve como "Configuracion inicial completada"); si no conoce una, muestra la clave tal cual. De los torneos solo se registran eliminar y volver a borrador; no se registran el resto de cambios de torneos, parches, lobbies ni marca, ni los
inicios de sesion. La tabla no se poda sola (ver
[operations.md](operations.md#retencion-del-registro-de-auditoria)).

## Torneos

Menu Gestionar torneos > nuevo torneo. Parametros (validados por el servidor):

| Campo | Rango |
|---|---|
| Nombre | 1-100 caracteres |
| Con fase de grupos (`groupStage`) | si (por defecto) o no; con `false` el torneo es una eliminatoria directa y se ignoran grupos, clasificados y partidos de grupo |
| Grupos | 1 a 8 |
| Clasificados por grupo | 1 a 4 (grupos x clasificados debe ser al menos 2) |
| Partidos por rival en grupo (ida / ida y vuelta) | 1 o 2 |
| Formato de la fase final (`finalFormat`) | `knockout` (por defecto), `league` o `none`; `none` exige 1 grupo y el lider de la liga es el campeon |
| Partidos por cruce (`knockoutLegs`, `finalLegs`) | 1 o 2; `knockoutLegs` vale para todas las rondas menos la final |
| Partidos por rival en la liguilla final (`finalLeagueLegs`) | 1 o 2 (solo con `league`) |
| Partido por el tercer puesto (`thirdPlace`) | si/no (solo con `knockout`, al menos 4 clasificados); se juega a partido unico |
| Fecha de inicio | opcional, ISO |
| Parche | opcional; habilita asignar equipos a cada inscripcion |

Flujo:

1. **Inscripciones:** elegir los jugadores (hasta 256) y, si el torneo tiene parche, el equipo
   de cada uno.
2. **Sorteo:** "Sortear (aleatorio)" o "Sortear (por orden)" (modo `seeded` de la API; el orden exacto lo decide el motor de sorteo, No verificado el criterio).
3. **Fase de grupos:** los resultados se cargan a mano en el editor de marcador (0-99) o llegan
   solos. El enlazador automatico revisa cada `LINKER_INTERVAL_SECS` (60 s por defecto) los
   pares de jugadores con un partido **pendiente** y busca el primer partido 1v1 de Sixserver
   entre ellos, terminado, aun no enlazado a otro partido de torneo y jugado despues del
   instante de referencia del partido (`since_epoch`, ver
   `evo-next/backend/src/tournaments/linker_repo.rs`). Al encontrarlo registra el resultado con
   origen `auto`, alineando local y visitante aunque en Sixserver hayan jugado al reves. Si el
   resultado automatico no es el que corresponde, corrigelo a mano.
4. **Fase final:** cuando todos los partidos de grupo estan jugados (si no, el servidor
   responde que quedan N partidos de grupo pendientes), `POST /api/admin/tournaments/{id}/advance`
   (alias: `/knockout`) abre la fase final segun el formato: eliminatoria, liguilla final o, con
   `none`, cierra el torneo. Una liga sin fase final y la liguilla final terminan solas al jugarse
   el ultimo partido; la eliminatoria, al decidirse la final (y el tercer puesto si existe). En
   eliminatoria el enlace automatico ignora los empates a partido unico; en un cruce a doble partido
   la vuelta solo se enlaza cuando el global no queda igualado. Si el global queda igualado se carga
   la vuelta a mano con el ganador por penales (`penaltiesWinner`).
   Los campos de formato que no aplican al `finalFormat` elegido se ignoran. Con tercer puesto
   activo, `advance` responde 422 si clasifican menos de 4 jugadores reales (p. ej. un solo
   grupo de 3), y el torneo sigue en grupos.

En el formulario de alta, **Primera fase** ofrece Grupos o Liga (un solo grupo) y **Fase final**
ofrece Sin fase final (solo en liga), Eliminatoria o Liguilla final; los campos de partidos por
cruce, final, tercer puesto y clasificados solo aparecen cuando aplican y se validan igual que en el
servidor. En la pantalla de gestion el boton "Pasar a fase final" llama a `/advance` (una liga sin fase
final no lo muestra: termina sola al jugarse el ultimo partido y sus resultados se siguen pudiendo
corregir; lo mismo vale para la liguilla final y la eliminatoria ya terminadas, donde el servidor
rechaza con 409 las correcciones que invalidarian rondas posteriores); cada partido de ida y vuelta tiene su propio editor de marcador, y el
selector de penales aparece, en cualquier partido del cruce, cuando ya no quedan partidos pendientes y el global queda igualado.

**Eliminatoria directa (`groupStage: false`).** No hay fase de grupos: el sorteo (`POST .../draw`,
`random` o `seeded`) asigna las posiciones de siembra y construye el cuadro en una sola operacion,
y el torneo pasa de borrador a `knockout` (no hay `/advance`: responde 409). Admite de 2 a 64
inscripciones, partido unico o ida y vuelta (`knockoutLegs`, `finalLegs`) y tercer puesto
(`thirdPlace`, al menos 4 inscripciones; se valida al sortear y devuelve 422 si no se cumple).
La siembra es la estandar (1 contra el ultimo, los dos mejores en mitades opuestas) y, si el
numero no es potencia de dos, los mejores sembrados pasan la primera ronda sin jugar (el partido
queda como una sola fila ya jugada). `finalFormat` solo puede ser `knockout` y `finalLeagueLegs`
no aplica (422). Marcadores, penales, correcciones, enlace automatico y podio funcionan igual que
en la fase final de un torneo con grupos; `standings` llega vacio y `tournament.groupStage` vale `false`.

En el panel, el formulario de alta ofrece `Eliminatorias directas` como formato: oculta grupos,
clasificados y fase final, y solo pide partidos por cruce, partidos de la final y tercer puesto. En
la gestion del torneo el boton pasa a `Sortear cuadro` y lleva directo al cuadro; el aviso de
tercer puesto con menos de 4 jugadores es orientativo y el rechazo (422) lo da el sorteo.

**Eliminar y volver a borrador.** Desde la lista de torneos y desde la gestion de un torneo:

- `DELETE /api/admin/tournaments/{id}` elimina el torneo en **cualquier estado** (204). En una
  sola transaccion borra el torneo y, por `ON DELETE CASCADE`, sus inscripciones y todos sus
  partidos (grupos, liguilla final, cruces, tercer puesto). Las tablas del servidor de juego
  (`six_matches`, `six_matches_played`) no se tocan.
- `POST /api/admin/tournaments/{id}/reset` ("Volver a borrador") borra todo lo que genero el
  sorteo (partidos de todas las fases y sus enlaces con partidos del servidor de juego) y las
  letras de grupo de las inscripciones, y devuelve el torneo a `draft` con el detalle como respuesta.
  Se conservan la configuracion y las inscripciones (jugadores y equipos); el orden de siembra queda
  como lo dejo el ultimo sorteo, asi que conviene revisar la lista antes de sortear otra vez.
  Responde 409 si ya es borrador y 404 si no existe.

Ambas requieren `tournaments.manage`, piden confirmacion en el panel (se pierden grupos, partidos y
resultados) y quedan en la auditoria.

Los jugadores ven los torneos en `/tournaments`: tabla unica en las ligas, liguilla final, cuadro con
global y partidos de cada cruce, tercer puesto y podio.

## Importar un parche

Sirve para que el torneo y las pantallas hablen de los equipos del parche que usa la
comunidad (clubes y selecciones con los nombres editados).

### Obtener el option file

En el PC con PES6 instalado, el archivo esta en:

```
Documentos\KONAMI\Pro Evolution Soccer 6\save\folder1\KONAMI-WIN32PES6OPT
```

Es el archivo de datos de opciones/edit que usan los parches. Sube el archivo **sin
modificar**.

### Importar

1. Menu Parches > "Importar parche".
2. Elegir el **Formato** (option file, CSV o JSON), el archivo (maximo 5 MB) y un nombre.
   Opcionalmente el "Hash de sixserver" (32 caracteres hexadecimales; se guarda como `sixPatchHash`; No verificado para que lo usa el resto del sistema).
3. "Vista previa" muestra lo que se va a importar sin guardarlo; luego "Importar".

Formatos:

- **Option file** (`KONAMI-WIN32PES6OPT`): lectura nativa. Se valida el tamano exacto y el
  checksum de cada bloque; si no cuadran se rechaza (ver
  [troubleshooting.md](troubleshooting.md#el-option-file-se-rechaza-422)). Importa equipos y
  jugadores editados.
- **CSV** (solo equipos): cabecera obligatoria con `team_index` y `name`; opcionales
  `abbreviation` (o `abbr`) y `kind` (`club` o `national`). Separador coma o punto y coma,
  UTF-8 (con o sin BOM).
- **JSON**: `{"teams": [{"index", "name", "abbr", "kind"}], "players": [{"index", "name",
  "shirtName", "teamIndex"}]}`; `players` es opcional.

### Limitaciones conocidas

- Los nombres de **selecciones nacionales** salen de las ranuras originales del juego, y los
  parches las reutilizan: una ranura puede traer el nombre original aunque el parche la use
  para otro equipo. Renombra los equipos afectados (Parches > Equipos >
  editar nombre). Los renombrados quedan marcados como "editado".
- El mapeo de equipos de **clubes** asume id de equipo = `73 + ranura`. Esta suposicion **no
  esta verificada** contra el trafico real de Sixserver. Si los equipos asignados no
  corresponden a lo que se ve en el juego, no confies en el mapeo y usa CSV/JSON con los
  indices que tengas confirmados.
- El archivo del jugador y su parche deben ser los mismos que usan los demas jugadores; la web
  no comprueba que coincidan con el roster de Sixserver.

### Asignar equipos a las inscripciones

En un torneo con parche, cada inscripcion puede llevar un `teamIndex` del parche. El servidor
rechaza un indice que no exista en el parche ("patch does not exist" o equipo inexistente).

## Emblemas de equipos (importar desde football-logos.cc)

Parches > Equipos > **Importar emblemas**. Los emblemas se ven solo en la web (listas de equipos,
clasificaciones, partidos y cuadros de torneos con parche); **no** se escriben en el option file.
Requiere el permiso `patches.manage`.

1. **Propuestas.** El servidor descarga una vez al dia el indice de football-logos.cc (su mapa de
   sitio de imagenes) y lo guarda en memoria. Para cada equipo sin emblema propone hasta 3
   candidatos por nombre (sin acentos, mayusculas ni palabras como FC/CF/Club/Deportivo; las
   selecciones solo se comparan con paginas "national team").
2. **Revision (obligatoria).** La tabla muestra el logo propuesto, el porcentaje de coincidencia y
   un selector de candidato. Solo se marcan por defecto las coincidencias de 85% o mas; revisa el
   resto a mano. Los equipos sin candidatos no se listan.
3. **Guardar.** Al confirmar, el servidor descarga cada imagen (PNG, maximo 2 MB, con pausa entre
   descargas) y la guarda en nuestra base de datos; no se enlaza a la web de origen. Las
   importaciones largas se envian por tandas de 25. Cada equipo informa su resultado.
4. **Quitar.** El boton de imagen de cada fila elimina el emblema (para volver a importarlo, quitalo
   y repite). Reimportar el parche conserva los emblemas por indice de equipo.

Seguridad: solo se descarga de `https://football-logos.cc` y `https://assets.football-logos.cc`,
sin seguir redirecciones fuera de esos hosts; se valida que el archivo sea un PNG.

### Licencia y credito

Los logos pertenecen a sus clubes. football-logos.cc los permite solo para uso informativo,
editorial o de aficionados, **no comercial** (no para productos comerciales, promocion o marca, ni
para sugerir afiliacion). **Todo uso exige el credito "Source: football-logos.cc"**: la web lo
muestra como "Emblemas: football-logos.cc" en el pie y en el dialogo de importacion; no lo
quites. Los logos editados o redimensionados tambien lo requieren. Si el sitio se usa con fines
comerciales, no uses esta funcion.

Limitaciones: las coincidencias por nombre pueden fallar con nombres inventados o muy distintos
(hay que revisarlas), el indice solo cubre lo que football-logos.cc publica, y los partidos del
historial de jugadores (solo traen el nombre del equipo, sin indice) no muestran emblema.

## Lobbies

Menu Lobbies. Crear, editar, reordenar y borrar lobbies:

- **Nombre:** unico (sin distinguir mayusculas), hasta 48 caracteres.
- **Tipo:** abierto, sin estadisticas (`noStats`) o restringido a divisiones (`A`, `3B`, `3A`,
  `2`, `1`).
- **Mostrar partidos** y **Verificar que todos tengan el mismo roster/parche**
  (`check_roster_hash`).

Los cambios **no** afectan al servidor hasta pulsar "Aplicar cambios (reiniciar servidor)",
que reinicia Sixserver y desconecta a todos los jugadores (la ventana de confirmacion muestra
cuantos hay en linea). Detalle en [operations.md](operations.md#aplicar-lobbies-que-ocurre).

Si la lista esta vacia y Sixserver usa el YAML, el boton "Importar lobbies actuales" copia a
la base de datos lo que esta corriendo. El boton de reinicio requiere que `SIXSERVER_ADMIN_*`
este configurado; si no, la pantalla lo indica.

## Marca (logo y nombre)

Menu Marca: nombre del sitio (hasta 40 caracteres) y logo.

- Formatos: **PNG, JPEG, GIF o WebP**, maximo 1 MB. **No se admite SVG** por seguridad.
- El tipo se detecta por los primeros bytes del archivo (magic bytes), no por la extension.
- "Quitar logo" vuelve al aspecto por defecto.
- El pie de pagina incluye los creditos a IkeC (autor de evo-League y Sixserver) y a
  Bucketcode; no se administran desde el panel.

## Jugadores en linea

El contador sale de la tabla `six_stats` (columna `onlineUsers`), que Sixserver actualiza
aproximadamente cada 60 segundos. Es un dato **aproximado**: puede ir con hasta ~1 minuto de
retraso, no incluye marca de tiempo y no distingue si Sixserver sigue vivo. Solo lo ven usuarios con sesion iniciada.

## Entorno de desarrollo local

Descrito en [`../DEV.md`](../DEV.md). Requiere `docker`, `cargo`, `node`/`npm`, `curl` y `jq`.

```bash
./evo-next/dev.sh up                           # MySQL 5.7 + backend + datos de prueba + Vite
./evo-next/dev.sh help                         # comandos y variables
./evo-next/dev.sh status                       # que corre y en que URL
./evo-next/dev.sh tournament-demo              # crea y sortea "Demo Cup"
./evo-next/dev.sh sim-match cr7 messi 2 1      # simula un partido 1v1 terminado
./evo-next/dev.sh set-online 12                # simula el contador de jugadores en linea
./evo-next/dev.sh logs [backend|frontend|db]
./evo-next/dev.sh down [--keep-db]
./evo-next/dev.sh reset
```

- App: `http://localhost:5173` (Vite redirige `/api` al backend en el puerto 8090).
- Credenciales de desarrollo (SOLO local; publicas): `devadmin` / `devpass1234` (admin);
  jugadores `cr7`, `messi`, `ronaldinho`, `zidane`, `maradona`, `pele`, `cruyff`, `xavi` con la
  misma contrasena. MySQL `root` / `devroot` en `127.0.0.1:33306`, base `evo`.
- El script no levanta Sixserver: el reinicio de lobbies no es probable en este entorno.
- Pruebas del backend: ver el final de `DEV.md` (requiere un MySQL desechable con
  `TEST_DATABASE_URL`).
