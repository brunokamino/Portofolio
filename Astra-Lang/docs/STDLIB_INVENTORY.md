# Python standard library inventory and Astra coverage

Snapshot generated with CPython 3.12.16's `sys.stdlib_module_names` (top-level names only).
The Python 3.14 manual is the API design reference. The name inventory includes
platform-specific, deprecated and implementation-specific entries. It is not a
count of public APIs, functions, subpackages, or a target of 100% parity.

- 301 total recognized names, 212 names without a leading underscore.
- Thirteen names have partial native implementations and one has an optional Tk adapter. The other 198 non-underscore names
  are not importable as built-in Astra modules in 0.7.0.
- Python's private/internal names (89 leading-underscore names) are excluded
  from the list; do not implement those by default.
- `builtins` and `gc` have related core functionality in Astra, not importable
  compatible modules. User-written `.astra` sibling modules are independent.

| Python top-level name | Astra 0.6 status |
| --- | --- |
| `abc` | Not implemented |
| `aifc` | Not implemented |
| `antigravity` | Not implemented |
| `argparse` | Partial native implementation |
| `array` | Not implemented |
| `ast` | Not implemented |
| `asyncio` | Not implemented |
| `atexit` | Not implemented |
| `audioop` | Not implemented |
| `base64` | Not implemented |
| `bdb` | Not implemented |
| `binascii` | Not implemented |
| `bisect` | Not implemented |
| `builtins` | Core functionality only; module not importable |
| `bz2` | Not implemented |
| `cProfile` | Not implemented |
| `calendar` | Not implemented |
| `cgi` | Not implemented |
| `cgitb` | Not implemented |
| `chunk` | Not implemented |
| `cmath` | Not implemented |
| `cmd` | Not implemented |
| `code` | Not implemented |
| `codecs` | Not implemented |
| `codeop` | Not implemented |
| `collections` | Not implemented |
| `colorsys` | Not implemented |
| `compileall` | Not implemented |
| `concurrent` | Not implemented |
| `configparser` | Not implemented |
| `contextlib` | Not implemented |
| `contextvars` | Not implemented |
| `copy` | Not implemented |
| `copyreg` | Not implemented |
| `crypt` | Not implemented |
| `csv` | Partial native implementation |
| `ctypes` | Not implemented |
| `curses` | Not implemented |
| `dataclasses` | Not implemented |
| `datetime` | Partial native implementation |
| `dbm` | Not implemented |
| `decimal` | Not implemented |
| `difflib` | Not implemented |
| `dis` | Not implemented |
| `doctest` | Not implemented |
| `email` | Not implemented |
| `encodings` | Not implemented |
| `ensurepip` | Not implemented |
| `enum` | Not implemented |
| `errno` | Not implemented |
| `faulthandler` | Not implemented |
| `fcntl` | Not implemented |
| `filecmp` | Not implemented |
| `fileinput` | Not implemented |
| `fnmatch` | Not implemented |
| `fractions` | Not implemented |
| `ftplib` | Not implemented |
| `functools` | Not implemented |
| `gc` | Core functionality only; module not importable |
| `genericpath` | Not implemented |
| `getopt` | Not implemented |
| `getpass` | Not implemented |
| `gettext` | Not implemented |
| `glob` | Not implemented |
| `graphlib` | Not implemented |
| `grp` | Not implemented |
| `gzip` | Not implemented |
| `hashlib` | Not implemented |
| `heapq` | Not implemented |
| `hmac` | Not implemented |
| `html` | Not implemented |
| `http` | Not implemented |
| `idlelib` | Not implemented |
| `imaplib` | Not implemented |
| `imghdr` | Not implemented |
| `importlib` | Not implemented |
| `inspect` | Not implemented |
| `io` | Partial native implementation |
| `ipaddress` | Not implemented |
| `itertools` | Not implemented |
| `json` | Partial native implementation |
| `keyword` | Not implemented |
| `lib2to3` | Not implemented |
| `linecache` | Not implemented |
| `locale` | Not implemented |
| `logging` | Partial native implementation |
| `lzma` | Not implemented |
| `mailbox` | Not implemented |
| `mailcap` | Not implemented |
| `marshal` | Not implemented |
| `math` | Partial native implementation |
| `mimetypes` | Not implemented |
| `mmap` | Not implemented |
| `modulefinder` | Not implemented |
| `msilib` | Not implemented |
| `msvcrt` | Not implemented |
| `multiprocessing` | Not implemented |
| `netrc` | Not implemented |
| `nis` | Not implemented |
| `nntplib` | Not implemented |
| `nt` | Not implemented |
| `ntpath` | Not implemented |
| `nturl2path` | Not implemented |
| `numbers` | Not implemented |
| `opcode` | Not implemented |
| `operator` | Not implemented |
| `optparse` | Not implemented |
| `os` | Partial native implementation |
| `ossaudiodev` | Not implemented |
| `pathlib` | Partial native implementation |
| `pdb` | Not implemented |
| `pickle` | Not implemented |
| `pickletools` | Not implemented |
| `pipes` | Not implemented |
| `pkgutil` | Not implemented |
| `platform` | Not implemented |
| `plistlib` | Not implemented |
| `poplib` | Not implemented |
| `posix` | Not implemented |
| `posixpath` | Not implemented |
| `pprint` | Not implemented |
| `profile` | Not implemented |
| `pstats` | Not implemented |
| `pty` | Not implemented |
| `pwd` | Not implemented |
| `py_compile` | Not implemented |
| `pyclbr` | Not implemented |
| `pydoc` | Not implemented |
| `pydoc_data` | Not implemented |
| `pyexpat` | Not implemented |
| `queue` | Not implemented |
| `quopri` | Not implemented |
| `random` | Partial native implementation |
| `re` | Partial native implementation |
| `readline` | Not implemented |
| `reprlib` | Not implemented |
| `resource` | Not implemented |
| `rlcompleter` | Not implemented |
| `runpy` | Not implemented |
| `sched` | Not implemented |
| `secrets` | Not implemented |
| `select` | Not implemented |
| `selectors` | Not implemented |
| `shelve` | Not implemented |
| `shlex` | Not implemented |
| `shutil` | Not implemented |
| `signal` | Not implemented |
| `site` | Not implemented |
| `smtplib` | Not implemented |
| `sndhdr` | Not implemented |
| `socket` | Not implemented |
| `socketserver` | Not implemented |
| `spwd` | Not implemented |
| `sqlite3` | Not implemented |
| `sre_compile` | Not implemented |
| `sre_constants` | Not implemented |
| `sre_parse` | Not implemented |
| `ssl` | Not implemented |
| `stat` | Not implemented |
| `statistics` | Partial native implementation |
| `string` | Not implemented |
| `stringprep` | Not implemented |
| `struct` | Not implemented |
| `subprocess` | Not implemented |
| `sunau` | Not implemented |
| `symtable` | Not implemented |
| `sys` | Not implemented |
| `sysconfig` | Not implemented |
| `syslog` | Not implemented |
| `tabnanny` | Not implemented |
| `tarfile` | Not implemented |
| `telnetlib` | Not implemented |
| `tempfile` | Not implemented |
| `termios` | Not implemented |
| `textwrap` | Not implemented |
| `this` | Not implemented |
| `threading` | Not implemented |
| `time` | Partial native implementation |
| `timeit` | Not implemented |
| `tkinter` | Experimental modal Tcl/Tk adapter |
| `token` | Not implemented |
| `tokenize` | Not implemented |
| `tomllib` | Not implemented |
| `trace` | Not implemented |
| `traceback` | Not implemented |
| `tracemalloc` | Not implemented |
| `tty` | Not implemented |
| `turtle` | Not implemented |
| `turtledemo` | Not implemented |
| `types` | Not implemented |
| `typing` | Not implemented |
| `unicodedata` | Not implemented |
| `unittest` | Not implemented |
| `urllib` | Not implemented |
| `uu` | Not implemented |
| `uuid` | Not implemented |
| `venv` | Not implemented |
| `warnings` | Not implemented |
| `wave` | Not implemented |
| `weakref` | Not implemented |
| `webbrowser` | Not implemented |
| `winreg` | Not implemented |
| `winsound` | Not implemented |
| `wsgiref` | Not implemented |
| `xdrlib` | Not implemented |
| `xml` | Not implemented |
| `xmlrpc` | Not implemented |
| `zipapp` | Not implemented |
| `zipfile` | Not implemented |
| `zipimport` | Not implemented |
| `zlib` | Not implemented |
| `zoneinfo` | Not implemented |
