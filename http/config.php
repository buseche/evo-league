<?php
 // Each value can be injected through the environment (EVO_DB_*), so deployments keep their
 // credentials out of this file. Without the variables the defaults below apply unchanged.
 // config.php is included more than once per request, hence the guard.
 if (!function_exists('evoEnv')) {
	 function evoEnv($name, $default) {
		 $value = getenv($name);
		 return ($value === false || $value === '') ? $default : $value;
	 }
 }
 $databaseserver = evoEnv('EVO_DB_HOST', "db"); //the address of your server, usually localhost, change it if you use a distant mysql database
 $databasename = evoEnv('EVO_DB_NAME', "evo"); //the name of your database on the mysql server
 $databaseuser = evoEnv('EVO_DB_USER', "root"); //the name of the database-user
 $databasepass = evoEnv('EVO_DB_PASSWORD', "password"); // the password to your database
 
 $wwwroot = "/var/www/html/";
 $leaguename = "yoursite.com"; // no www. prefix!
 $directory = "http://".$leaguename; //the full URL (including www.)
?>