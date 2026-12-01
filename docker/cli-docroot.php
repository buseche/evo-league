<?php
// The cron scripts run under the CLI SAPI, where DOCUMENT_ROOT is empty, but the legacy
// site files build their include paths from it (http/variables.php). Preloaded through
// auto_prepend_file so the site code itself stays untouched.
if (empty($_SERVER['DOCUMENT_ROOT'])) {
    $_SERVER['DOCUMENT_ROOT'] = '/var/www/html';
}
