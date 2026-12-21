"""Exercise bounded executable cleanup without waiting or requiring Windows."""
import errno
from pathlib import Path
import unittest
from unittest.mock import Mock, call, patch

from executable_cleanup import unlink_executable


def permission_error(winerror):
    error = PermissionError(errno.EACCES, "executable is unavailable", "astra.exe")
    if winerror is not None:
        error.winerror = winerror
    return error


class ExecutableCleanupTests(unittest.TestCase):
    def test_transient_sharing_and_lock_violations_recover(self):
        path = Mock(spec=Path)
        path.unlink.side_effect = [permission_error(32), permission_error(33), None]
        with patch("executable_cleanup.time.sleep") as sleep:
            self.assertIsNone(unlink_executable(path))
        self.assertEqual(path.unlink.call_args_list, [call(), call(), call()])
        self.assertEqual(sleep.call_args_list, [call(0.2), call(0.2)])

    def test_persistent_lock_exhausts_retries_and_propagates(self):
        for winerror in (32, 33):
            with self.subTest(winerror=winerror):
                path = Mock(spec=Path)
                error = permission_error(winerror)
                path.unlink.side_effect = error
                with patch("executable_cleanup.time.sleep") as sleep:
                    with self.assertRaises(PermissionError) as raised:
                        unlink_executable(path)
                self.assertIs(raised.exception, error)
                self.assertEqual(path.unlink.call_args_list, [call()] * 25)
                self.assertEqual(sleep.call_args_list, [call(0.2)] * 24)

    def test_other_permission_errors_propagate_without_sleep(self):
        for winerror in (None, 5, 13):
            with self.subTest(winerror=winerror):
                path = Mock(spec=Path)
                error = permission_error(winerror)
                path.unlink.side_effect = error
                with patch("executable_cleanup.time.sleep") as sleep:
                    with self.assertRaises(PermissionError) as raised:
                        unlink_executable(path)
                self.assertIs(raised.exception, error)
                path.unlink.assert_called_once_with()
                sleep.assert_not_called()

    def test_immediate_success_does_not_sleep(self):
        path = Mock(spec=Path)
        with patch("executable_cleanup.time.sleep") as sleep:
            self.assertIsNone(unlink_executable(path))
        path.unlink.assert_called_once_with()
        sleep.assert_not_called()


if __name__ == "__main__":
    unittest.main()
