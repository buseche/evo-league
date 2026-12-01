"""
Lobby definitions stored in the database (managed by the web app).

Rows are converted into the same dict structure that the yaml loader in
config.py consumes, so the typeCode logic lives in one place only.
"""

import ast

import log

# bit position of each division in a restricted lobby's typeCode
DIVISION_BITS = {'A': 0, '3B': 1, '3A': 2, '2': 3, '1': 4}
DIVISION_ORDER = ['A', '3B', '3A', '2', '1']

MAX_NAME_LENGTH = 48
CONNECT_TIMEOUT = 5

SELECT_SQL = ('SELECT name, lobby_type, show_matches, check_roster_hash '
              'FROM evo_lobbies ORDER BY position ASC, id ASC')
DELETE_ACTIVE_SQL = 'DELETE FROM evo_lobbies_active'
INSERT_ACTIVE_SQL = (
    'INSERT INTO evo_lobbies_active (position, name, lobby_type, '
    'show_matches, check_roster_hash, source, started_at) '
    'VALUES (%s, %s, %s, %s, %s, %s, %s)')


_pending = []


def note(message):
    # the log observer is only installed after the .tac finishes loading,
    # so startup messages are queued and emitted from the reactor
    _pending.append(message)


def flushLog():
    while _pending:
        log.msg(_pending.pop(0))


def parseLobbyType(text):
    """'open' | 'noStats' | 'A,3B' -> 'open' | 'noStats' | ['A','3B']."""
    value = (text or '').strip()
    if value in ('open', 'noStats'):
        return value
    divisions = [part.strip() for part in value.split(',')]
    for division in divisions:
        if division not in DIVISION_BITS:
            raise ValueError('unrecognized lobby type "%s"' % value)
    return divisions


def rowToItem(row):
    """Convert (name, lobby_type, show_matches, check_roster_hash)."""
    name, lobbyType, showMatches, checkRosterHash = row
    name = (name or '').strip()
    if isinstance(name, type(u'')):
        # protocol packets are built from byte strings, as with yaml names
        name = name.encode('utf-8')
    if not name:
        raise ValueError('empty lobby name')
    if len(name) > MAX_NAME_LENGTH:
        raise ValueError('lobby name too long: "%s"' % name)
    return {'name': name,
            'type': parseLobbyType(lobbyType),
            'showMatches': bool(showMatches),
            'checkRosterHash': int(bool(checkRosterHash))}


def rowsToItems(rows):
    """Return (items, errors); invalid rows are skipped, not fatal."""
    items, errors = [], []
    for row in rows:
        try:
            items.append(rowToItem(row))
        except ValueError as e:
            errors.append('%s (row: %r)' % (e, tuple(row)))
    return items, errors


def lobbyTypeToDbString(typeStr):
    """Normalize Lobby.typeStr (e.g. "['A', '3B']") to the DB format."""
    if typeStr in ('open', 'noStats'):
        return typeStr
    try:
        divisions = ast.literal_eval(typeStr)
        if isinstance(divisions, (list, tuple)) and divisions:
            wanted = [str(d) for d in divisions]
            if all(d in DIVISION_BITS for d in wanted):
                return ','.join(
                    d for d in DIVISION_ORDER if d in wanted)
    except (ValueError, SyntaxError):
        pass
    return 'open'


def lobbiesToActiveRows(lobbies, source, startedAt):
    return [(i + 1, l.name, lobbyTypeToDbString(l.typeStr),
             int(bool(l.showMatches)), int(bool(l.checkRosterHash)),
             source, startedAt)
            for i, l in enumerate(lobbies)]


def _connect(dbConfig, host):
    import MySQLdb # aliased to pymysql by the image build
    return MySQLdb.connect(
        host=host, user=dbConfig.user, passwd=dbConfig.password,
        db=dbConfig.name, port=dbConfig.port, charset='utf8',
        connect_timeout=CONNECT_TIMEOUT)


def loadLobbyItems(dbConfig):
    """
    Blocking read, only meant for startup before the reactor runs.
    Returns the list of valid lobby items, or None to use the yaml.
    """
    try:
        conn = _connect(dbConfig, dbConfig.readServers[0])
        try:
            cur = conn.cursor()
            cur.execute(SELECT_SQL)
            rows = cur.fetchall()
        finally:
            conn.close()
    except Exception as e:
        note('Lobbies: could not read evo_lobbies (%s: %s); '
                'using yaml' % (e.__class__.__name__, e))
        return None
    if not rows:
        note('Lobbies: evo_lobbies is empty; using yaml')
        return None
    items, errors = rowsToItems(rows)
    for error in errors:
        note('ERROR: Lobbies: skipping invalid evo_lobbies row: %s'
                % error)
    if not items:
        note('ERROR: Lobbies: no valid rows in evo_lobbies; using yaml')
        return None
    return items


def storeActiveSnapshot(dbConfig, lobbies, source, startedAt):
    """Best effort: a failure here must never prevent startup."""
    rows = lobbiesToActiveRows(lobbies, source, startedAt)
    try:
        conn = _connect(dbConfig, dbConfig.writeServers[0])
        try:
            cur = conn.cursor()
            cur.execute(DELETE_ACTIVE_SQL)
            cur.executemany(INSERT_ACTIVE_SQL, rows)
            conn.commit()
        finally:
            conn.close()
        note('Lobbies: stored %d active lobbies (source=%s)'
                % (len(rows), source))
    except Exception as e:
        note('Lobbies: could not store evo_lobbies_active (%s: %s)'
                % (e.__class__.__name__, e))
