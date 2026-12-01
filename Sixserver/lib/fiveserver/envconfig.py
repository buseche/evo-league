"""
Environment overrides for the yaml configuration.

Deployments inject credentials and the public IP through environment
variables so no secret has to live in a file of the repository. Every
function here is pure (the environment is a parameter) and, when no
variable is set, returns nothing to change: behavior stays exactly that
of the yaml files.
"""

DB_VARS = (
    ('EVO_DB_NAME', 'name'),
    ('EVO_DB_USER', 'user'),
    ('EVO_DB_PASSWORD', 'password'),
)
ADMIN_VARS = (
    ('EVO_ADMIN_USER', 'AdminUser'),
    ('EVO_ADMIN_PASSWORD', 'AdminPassword'),
)


def _value(env, name):
    # an empty variable is what compose passes when it is unset in .env
    value = env.get(name)
    if value is None or value == '':
        return None
    return value


def _port(raw):
    try:
        port = int(raw)
    except ValueError:
        port = 0
    if not 0 < port < 65536:
        raise ValueError('EVO_DB_PORT must be a TCP port number')
    return port


def overrideDb(dbSection, env):
    """Return a copy of the yaml DB section with the env values applied."""
    result = dict(dbSection or {})
    for var, key in DB_VARS:
        value = _value(env, var)
        if value is not None:
            result[key] = value
    host = _value(env, 'EVO_DB_HOST')
    if host is not None:
        result['readServers'] = [host]
        result['writeServers'] = [host]
    port = _value(env, 'EVO_DB_PORT')
    if port is not None:
        result['port'] = _port(port)
    return result


def serverChanges(cfg, env):
    """Top-level sixserver.yaml keys to replace, empty if none apply."""
    changes = {}
    serverIp = _value(env, 'EVO_SERVER_IP')
    if serverIp is not None:
        changes['ServerIP'] = serverIp
    dbVars = [var for var, _ in DB_VARS] + ['EVO_DB_HOST', 'EVO_DB_PORT']
    if any(_value(env, var) is not None for var in dbVars):
        changes['DB'] = overrideDb(cfg.get('DB'), env)
    return changes


def adminChanges(env):
    """Top-level admin6.yaml keys to replace, empty if none apply."""
    changes = {}
    for var, key in ADMIN_VARS:
        value = _value(env, var)
        if value is not None:
            changes[key] = value
    return changes


def describe(changes):
    """Log-safe summary: which keys were overridden, never their values."""
    return ', '.join(sorted(changes))
