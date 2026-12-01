import unittest

from fiveserver import lobbies_db as ldb


class FakeLobby(object):
    def __init__(self, name, typeStr, showMatches=True, checkRosterHash=True):
        self.name = name
        self.typeStr = typeStr
        self.showMatches = showMatches
        self.checkRosterHash = checkRosterHash


class ParseTypeTest(unittest.TestCase):

    def test_keywords(self):
        self.assertEqual('open', ldb.parseLobbyType('open'))
        self.assertEqual('noStats', ldb.parseLobbyType('noStats'))

    def test_division_list(self):
        self.assertEqual(['A', '3B'], ldb.parseLobbyType('A,3B'))
        self.assertEqual(['1'], ldb.parseLobbyType(' 1 '))

    def test_invalid(self):
        for bad in ['', None, 'bogus', 'A,,3B', 'A,X', 'OPEN']:
            self.assertRaises(ValueError, ldb.parseLobbyType, bad)


class RowsTest(unittest.TestCase):

    def test_row_to_item(self):
        item = ldb.rowToItem(('Europe', 'A,3B', 1, 0))
        self.assertEqual(
            {'name': 'Europe', 'type': ['A', '3B'],
             'showMatches': True, 'checkRosterHash': 0}, item)

    def test_empty_and_long_name_rejected(self):
        self.assertRaises(ValueError, ldb.rowToItem, ('  ', 'open', 1, 1))
        self.assertRaises(ValueError, ldb.rowToItem, ('x' * 49, 'open', 1, 1))

    def test_invalid_rows_skipped_order_kept(self):
        items, errors = ldb.rowsToItems([
            ('B', 'open', 1, 1), ('bad', 'zzz', 1, 1), ('', 'open', 1, 1),
            ('A', 'noStats', 0, 1)])
        self.assertEqual(['B', 'A'], [i['name'] for i in items])
        self.assertEqual(2, len(errors))


class ActiveSnapshotTest(unittest.TestCase):

    def test_type_normalization(self):
        self.assertEqual('open', ldb.lobbyTypeToDbString('open'))
        self.assertEqual('noStats', ldb.lobbyTypeToDbString('noStats'))
        self.assertEqual('A,3B', ldb.lobbyTypeToDbString("['3B', 'A']"))
        self.assertEqual('open', ldb.lobbyTypeToDbString('garbage'))
        self.assertEqual('open', ldb.lobbyTypeToDbString("['X']"))

    def test_rows(self):
        rows = ldb.lobbiesToActiveRows(
            [FakeLobby('L1', 'open'), FakeLobby('L2', "['A']", False, False)],
            'yaml', 'T')
        self.assertEqual((1, 'L1', 'open', 1, 1, 'yaml', 'T'), rows[0])
        self.assertEqual((2, 'L2', 'A', 0, 0, 'yaml', 'T'), rows[1])


if __name__ == '__main__':
    unittest.main()
