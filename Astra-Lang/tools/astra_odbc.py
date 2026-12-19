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


def main():
    raw = sys.stdin.buffer.read(1048577)
    if len(raw) > 1048576:
        raise ValueError("plan too large")
    plan = json.loads(raw)
    sql, args = compile_plan(plan)
    if sys.argv[1:] == ["--check"]:
        print(sql)
        return
    if sys.argv[1:] != ["--allow-db"]:
        raise SystemExit("use --check or --allow-db")
    import pyodbc
    with closing(pyodbc.connect(os.environ["ASTRA_ODBC"], timeout=10)) as conn:
        conn.timeout = 30
        with closing(conn.cursor()) as cursor:
            cursor.execute(sql, *args)
            for row in cursor:
                print(json.dumps(dict(zip(plan["fields"], row)), default=scalar, allow_nan=False))


if __name__ == "__main__":
    main()
