"""Remove a copied executable after its subprocess has exited."""
from pathlib import Path
import time


def unlink_executable(path: Path) -> None:
    """Retry Windows sharing/lock violations with at most 24 waits of 0.2s."""
    for attempt in range(25):
        try:
            path.unlink()
            return
        except PermissionError as error:
            if getattr(error, "winerror", None) not in (32, 33) or attempt == 24:
                raise
            time.sleep(0.2)
