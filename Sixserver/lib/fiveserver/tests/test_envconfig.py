import os
import tempfile
import unittest

from fiveserver import envconfig
from fiveserver.config import YamlConfig


class DbOverridesTest(unittest.TestCase):

    BASE = {'name': 'evo', 'user': 'u', 'password': 'p',
            'readServers': ['db'], 'writeServers': ['db'],
            'sharePool': True}

    def test_unset_returns_equal_copy(self):
        result = envconfig.overrideDb(self.BASE, {})
        self.assertEqual(self.BASE, result)
        self.assertFalse(result is self.BASE)

    def test_empty_values_count_as_unset(self):
        env = {'EVO_DB_HOST': '', 'EVO_DB_PASSWORD': ''}
        self.assertEqual(self.BASE, envconfig.overrideDb(self.BASE, env))

    def test_overrides_credentials_and_name(self):
        env = {'EVO_DB_NAME': 'pes6', 'EVO_DB_USER': 'x',
               'EVO_DB_PASSWORD': 'secret'}
        result = envconfig.overrideDb(self.BASE, env)
        self.assertEqual('pes6', result['name'])
        self.assertEqual('x', result['user'])
        self.assertEqual('secret', result['password'])
        self.assertEqual(['db'], result['readServers'])

    def test_host_replaces_both_server_lists(self):
        result = envconfig.overrideDb(
            self.BASE, {'EVO_DB_HOST': 'mysql.internal'})
        self.assertEqual(['mysql.internal'], result['readServers'])
        self.assertEqual(['mysql.internal'], result['writeServers'])

    def test_port_is_int(self):
        result = envconfig.overrideDb(self.BASE, {'EVO_DB_PORT': '3307'})
        self.assertEqual(3307, result['port'])

    def test_invalid_port_rejected(self):
        for bad in ['abc', '0', '70000']:
            self.assertRaises(ValueError, envconfig.overrideDb,
                              self.BASE, {'EVO_DB_PORT': bad})

    def test_does_not_mutate_input(self):
        envconfig.overrideDb(self.BASE, {'EVO_DB_HOST': 'h'})
        self.assertEqual(['db'], self.BASE['readServers'])

    def test_missing_db_section_starts_empty(self):
        result = envconfig.overrideDb(None, {'EVO_DB_USER': 'x'})
        self.assertEqual({'user': 'x'}, result)


class ServerOverridesTest(unittest.TestCase):

    def test_nothing_set(self):
        self.assertEqual({}, envconfig.serverChanges({'ServerIP': 'auto'}, {}))

    def test_server_ip(self):
        changes = envconfig.serverChanges(
            {'ServerIP': 'auto'}, {'EVO_SERVER_IP': '203.0.113.7'})
        self.assertEqual('203.0.113.7', changes['ServerIP'])

    def test_db_change_only_when_a_db_var_is_set(self):
        cfg = {'DB': {'name': 'evo'}}
        self.assertFalse('DB' in envconfig.serverChanges(cfg, {}))
        changes = envconfig.serverChanges(cfg, {'EVO_DB_NAME': 'pes6'})
        self.assertEqual({'name': 'pes6'}, changes['DB'])


class AdminOverridesTest(unittest.TestCase):

    def test_nothing_set(self):
        self.assertEqual({}, envconfig.adminChanges({}))

    def test_user_and_password(self):
        changes = envconfig.adminChanges(
            {'EVO_ADMIN_USER': 'root', 'EVO_ADMIN_PASSWORD': 'pw'})
        self.assertEqual({'AdminUser': 'root', 'AdminPassword': 'pw'},
                         changes)


class DescribeTest(unittest.TestCase):

    def test_lists_keys_never_values(self):
        text = envconfig.describe(
            {'DB': {'password': 'topsecret'}, 'ServerIP': 'topsecret'})
        self.assertTrue('DB' in text and 'ServerIP' in text)
        self.assertFalse('topsecret' in text)


class YamlOverrideTest(unittest.TestCase):

    def setUp(self):
        handle, self.path = tempfile.mkstemp(suffix='.yaml')
        os.write(handle, 'ServerIP: auto\nAdminUser: admin\n')
        os.close(handle)

    def tearDown(self):
        os.remove(self.path)

    def test_override_visible_through_attributes(self):
        cfg = YamlConfig(self.path)
        cfg.override({'ServerIP': '203.0.113.7', 'New': 'x'})
        self.assertEqual('203.0.113.7', cfg.ServerIP)
        self.assertEqual('x', cfg.get('New'))

    def test_save_keeps_file_values_for_overridden_keys(self):
        cfg = YamlConfig(self.path)
        cfg.override({'ServerIP': '203.0.113.7', 'New': 'x'})
        cfg.override({'ServerIP': '198.51.100.1'})
        cfg.Other = 'kept'
        cfg.save()
        saved = open(self.path).read()
        self.assertTrue('ServerIP: auto' in saved)
        self.assertFalse('203.0.113.7' in saved or '198.51.100.1' in saved)
        self.assertFalse('New' in saved)
        self.assertTrue('Other: kept' in saved)


if __name__ == '__main__':
    unittest.main()
