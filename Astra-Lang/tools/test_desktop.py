"""Test Tcl event wiring without creating a window. Requires tclsh."""
from pathlib import Path
import os
import subprocess
import unittest

script = (Path(__file__).resolve().parents[1] / "crates/vm/src/button.tcl").read_text()
mock = r"""
package provide Tk 8.6
proc wm {args} {}
proc pack {args} {}
proc bind {args} {}
proc focus {args} {}
namespace eval ttk {}
proc ttk::button {path args} {
    set ::callback [dict get $args -command]
    if {[dict get $args -text] ne {[exit 99]}} {exit 98}
}
proc tkwait {args} {
    if {$::env(ACTION) eq "click"} {uplevel #0 $::callback}
}
"""


class Desktop(unittest.TestCase):
    def test_click_and_close(self):
        for action, code in [("click", 10), ("close", 0)]:
            env = dict(os.environ, ACTION=action, ASTRA_WINDOW_TITLE="Title",
                       ASTRA_WINDOW_LABEL="[exit 99]")
            result = subprocess.run(["tclsh"], input=mock + script, env=env, text=True, timeout=5)
            self.assertEqual(result.returncode, code)


if __name__ == "__main__":
    unittest.main()
