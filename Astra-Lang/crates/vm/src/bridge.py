"""Optional SQL Server reader. Accept one JSON plan from a trusted Astra program."""
import datetime
import decimal
import json
import os
import re
import sys
from contextlib import closing


def identifier(value):
    if not isinstance(value, str) or not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]{0,127}", value):
        raise ValueError("invalid SQL Server identifier")
    return "[" + value + "]"


def compile_plan(plan):
    fields, filters, limit = plan["fields"], plan["filters"], plan["limit"]
    if type(limit) is not int or not 1 <= limit <= 10000:
        raise ValueError("invalid limit")
    if not isinstance(fields, list) or not 1 <= len(fields) <= 128:
        raise ValueError("expected 1..128 columns")
    names = ", ".join(map(identifier, fields))
    if len(set(s.lower() for s in fields)) != len(fields):
        raise ValueError("duplicate field")
    table = identifier(plan["schema"]) + "." + identifier(plan["table"])
    sql = f"SELECT TOP (?) {names} FROM {table}"
    args, terms = [limit], []
    if not isinstance(filters, list) or len(filters) > 32:
        raise ValueError("expected up to 32 filters")
    for item in filters:
        if not isinstance(item, list) or len(item) != 3:
            raise ValueError("expected field, operator and value")
        field, op, value = item
        if field not in fields or op not in ("=", "!=", ">", ">=", "<", "<="):
            raise ValueError("invalid filter")
        name = identifier(field)
        if value is None:
            if op not in ("=", "!="):
                raise ValueError("invalid null test")
            terms.append(name + (" IS NULL" if op == "=" else " IS NOT NULL"))
        elif isinstance(value, (str, int, float)):
            terms.append(f"{name} {op} ?")
            args.append(value)
        else:
            raise ValueError("expected scalar")
    if terms:
        sql += " WHERE " + " AND ".join(terms)
    return sql + " ORDER BY " + identifier(fields[0]), args


def scalar(value):
    if isinstance(value, (datetime.date, datetime.time)):
        return value.isoformat()
    if isinstance(value, decimal.Decimal):
        return str(value)
    raise TypeError("unsupported value type")



def sheet_read(path, sheet, start, count):
    import openpyxl
    if type(start) is not int or start < 2 or type(count) is not int or not 1 <= count <= 10000:
        raise ValueError("invalid worksheet batch")
    book = openpyxl.load_workbook(path, read_only=True, data_only=True)
    try:
        ws = book[sheet] if sheet is not None else book.active
        names = list(next(ws.iter_rows(min_row=1, max_row=1, values_only=True)))
        if any(not isinstance(k, str) or not k for k in names) or len(set(names)) != len(names):
            raise ValueError("expected nonempty distinct headers")
        return [dict(zip(names, row)) for row in ws.iter_rows(
            min_row=start, max_row=start + count - 1, values_only=True)]
    finally:
        book.close()


def sheet_write(path, rows):
    from openpyxl import Workbook
    from openpyxl.cell import WriteOnlyCell
    if not rows or not str(path).lower().endswith(".xlsx"):
        raise ValueError("expected nonempty rows and xlsx path")
    names = list(rows[0])
    if not names or any(row.keys() != rows[0].keys() for row in rows):
        raise ValueError("inconsistent columns")
    book = Workbook(write_only=True)
    ws = book.create_sheet("Dados")
    def cell(value):
        c = WriteOnlyCell(ws, value=value)
        if isinstance(value, str):
            c.data_type = "s"
        return c
    ws.append([cell(k) for k in names])
    for row in rows:
        ws.append([cell(row[k]) for k in names])
    with open(path, "xb") as target:
        book.save(target)
    return len(rows)


def window(title, controls):
    import tkinter as tk
    from tkinter import ttk
    root = tk.Tk()
    root.title(title)
    panel = ttk.Frame(root, padding=18)
    panel.pack(fill="both", expand=True)
    inputs, result = {}, {}
    def submit(name):
        result.update(action=name, values={k: v.get() for k, v in inputs.items()})
        root.destroy()
    for kind, name, value in controls:
        if kind == "label":
            widget = ttk.Label(panel, text=value)
        elif kind == "input":
            inputs[name] = tk.StringVar(value=value)
            widget = ttk.Entry(panel, textvariable=inputs[name])
        elif kind == "button":
            widget = ttk.Button(panel, text=value, command=lambda n=name: submit(n))
        elif kind == "bars":
            widget = tk.Canvas(panel, height=max(45, 26 * len(value)), width=470, bg="white")
            peak = max([1] + [abs(float(v)) for v in value.values()])
            for i, (label, v) in enumerate(value.items()):
                y = 5 + i * 26
                widget.create_text(8, y+9, text=label, anchor="w")
                widget.create_rectangle(135, y, 135 + 230*abs(float(v))/peak, y+18,
                                        fill="#127c75" if v >= 0 else "#ae3948", outline="")
                widget.create_text(375, y+9, text=str(v), anchor="w")
        elif kind == "table":
            keys = list(value[0]) if value else []
            widget = ttk.Treeview(panel, columns=keys, show="headings", height=8)
            for key in keys:
                widget.heading(key, text=key)
            for row in value:
                widget.insert("", "end", values=[row[k] for k in keys])
        else:
            raise ValueError("unknown widget")
        widget.pack(fill="x", pady=4)
    root.mainloop()
    return result


def serve_once(port, body):
    from http.server import BaseHTTPRequestHandler, HTTPServer
    if type(port) is not int or not 1024 <= port <= 65535:
        raise ValueError("invalid port")
    class Handler(BaseHTTPRequestHandler):
        def setup(self):
            super().setup()
            self.connection.settimeout(5)
        def do_GET(self):
            content = json.dumps(body, allow_nan=False).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(content)))
            self.end_headers()
            self.wfile.write(content)
            self.server.received = self.path
        def log_message(self, *args):
            pass
    with HTTPServer(("127.0.0.1", port), Handler) as server:
        server.timeout = 30
        server.received = None
        server.handle_request()
        return server.received


def dispatch(req, flags):
    io, db, gui, net = flags
    op, args = req
    if op == "version":
        return sys.version.split()[0]
    if op == "bigint":
        a, sign, b = args
        import operator
        return str({"+": operator.add, "-": operator.sub, "*": operator.mul,
                    "//": operator.floordiv, "%": operator.mod}[sign](int(a), int(b)))
    if op == "numpy.dot":
        import numpy
        return numpy.dot(*args).tolist()
    if op == "pandas.group_sum":
        import pandas
        rows, group, field = args
        return pandas.DataFrame(rows).groupby(group, as_index=False)[field].sum().to_dict("records")
    if io and op == "async.hashes":
        import asyncio
        import hashlib
        def hash_file(path):
            digest = hashlib.sha256()
            with open(path, "rb") as source:
                for chunk in iter(lambda: source.read(65536), b""):
                    digest.update(chunk)
            return digest.hexdigest()
        async def hashes(paths):
            gate = asyncio.Semaphore(4)
            async def task(path):
                async with gate:
                    return await asyncio.to_thread(hash_file, path)
            return await asyncio.gather(*(task(p) for p in paths))
        if len(args[0]) > 256:
            raise ValueError("max 256 files")
        return asyncio.run(hashes(args[0]))
    if op == "async.squares":
        import asyncio
        async def compute():
            async def square(x):
                return x * x
            return await asyncio.gather(*(square(x) for x in args[0]))
        if len(args[0]) > 10000 or not all(type(x) is int for x in args[0]):
            raise ValueError("expected at most 10000 integers")
        return asyncio.run(compute())
    if op == "delay":
        import time
        if not 0 <= args[0] <= 60:
            raise ValueError("delay must be 0..60 seconds")
        time.sleep(args[0])
        return True
    if op == "pid":
        return os.getppid()
    if op == "draft":
        from email.message import EmailMessage
        msg = EmailMessage()
        msg["To"], msg["Subject"] = args[:2]
        msg.set_content(args[2])
        return msg.as_string()
    if io and op == "excel.read":
        return sheet_read(*args)
    if io and op == "excel.write":
        return sheet_write(*args)
    if io and op == "pdf":
        from reportlab.pdfgen.canvas import Canvas
        from reportlab.lib.pagesizes import A4
        path, lines = args
        with open(path, "xb") as target:
            pdf = Canvas(target, pagesize=A4)
            y = 795
            for line in lines:
                if y < 45:
                    pdf.showPage()
                    y = 795
                pdf.drawString(36, y, str(line))
                y -= 16
            pdf.save()
        return len(lines)
    if gui and op == "window":
        return window(*args)
    if net and op == "serve":
        return serve_once(*args)
    if db and net and op == "sqlserver":
        import pyodbc
        sql, values = compile_plan(args[0])
        with closing(pyodbc.connect(os.environ["ASTRA_ODBC"], timeout=10)) as conn:
            conn.timeout = 30
            with closing(conn.cursor()) as cursor:
                cursor.execute(sql, *values)
                return [dict(zip(args[0]["fields"], row)) for row in cursor]
    raise PermissionError("operation unavailable or permission missing")


if __name__ == "__main__":
    try:
        result = dispatch(json.load(sys.stdin), [s == "true" for s in sys.argv[1:]])
        data = json.dumps(result, default=scalar, allow_nan=False, separators=(",", ":"))
        if len(data) > 1048576:
            raise ValueError("use smaller batches")
        sys.stdout.write(data)
    except Exception as exc:
        print("bridge:", type(exc).__name__, file=sys.stderr)
        sys.exit(1)
