# Guia del administrador

Para ver el menu de administracion la cuenta necesita una fila en `weblm_admin` con
`admin_full = 'yes'` (ver [deploy-vps.md](deploy-vps.md#12-primera-cuenta-de-administrador)).
Las pantallas estan en `/admin/tournaments`, `/admin/patches`, `/admin/lobbies` y
`/admin/branding`. Un usuario sin rol recibe 403 "administrator access required" en la API.

## Torneos

Menu Administrar torneos > nuevo torneo. Parametros (validados por el servidor):

| Campo | Rango |
|---|---|
| Nombre | 1-100 caracteres |
| Grupos | 1 a 8 |
| Clasificados por grupo | 1 a 4 (grupos x clasificados debe ser al menos 2) |
| Partidos por rival en grupo (ida / ida y vuelta) | 1 o 2 |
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
4. **Eliminatoria:** cuando todos los partidos de grupo estan jugados (si no, el servidor
   responde que quedan N partidos de grupo pendientes), "Generar eliminatoria". En
   eliminatoria el enlace automatico ignora los empates; para un empate cargado a mano
   se indica el ganador por penales.

Los jugadores ven los torneos en `/tournaments`.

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

1. Administracion > Parches > "Importar parche".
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
  para otro equipo. Renombra los equipos afectados (Administracion > Parches > Equipos >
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

## Lobbies

Administracion > Lobbies. Crear, editar, reordenar y borrar lobbies:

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

Administracion > Marca: nombre del sitio (hasta 40 caracteres) y logo.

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
