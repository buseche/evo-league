#!/bin/sh
LOGFILE="/var/log/sixserver/maintenance.log"
date >> $LOGFILE

# In Docker, MySQL lives on the "db" host (evo_net network). Credentials come from the
# EVO_DB_* variables (same names as http/config.php); the defaults keep the local setup.
DB_HOST="${EVO_DB_HOST:-db}"
DB_NAME="${EVO_DB_NAME:-evo}"
DB_USER="${EVO_DB_USER:-root}"
# Passed through the environment so it does not show up in the process list.
MYSQL_PWD="${EVO_DB_PASSWORD:-password}"
export MYSQL_PWD
sql() {
    mysql -h "$DB_HOST" -u"$DB_USER" -e "$1" "$DB_NAME"
}

sql 'SELECT onlineUsers FROM six_stats' >> $LOGFILE

echo "Setting maintenance=1..." >> $LOGFILE
sql 'UPDATE six_stats SET maintenance=1'

echo "Sleeping 20 Minutes..."  >> $LOGFILE
sleep 20m

date >> $LOGFILE

sql 'SELECT onlineUsers FROM six_stats' >> $LOGFILE

echo "Restarting Sixserver..." >> $LOGFILE
# In Docker, the restart is done by sending SIGHUP to the twistd process inside the sixserver container
kill -HUP $(cat /opt/sixserver/sixserver.pid 2>/dev/null) 2>/dev/null || echo "Sixserver not running or pid not found" >> $LOGFILE

echo "Setting maintenance=0..."  >> $LOGFILE
sql 'UPDATE six_stats SET maintenance=0'

echo "Done." >> $LOGFILE
