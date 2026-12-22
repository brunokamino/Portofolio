//! Resources belong to one VM. IDs never return to the free pool.
use super::*;
use crate::limits::{
    OPEN_RESOURCES, SQL_BLOB_BYTES, SQL_BYTES, SQL_CELLS, SQL_INTERVAL, SQL_ROWS, SQL_SECONDS,
};
use astra_bytecode::NativeModule as M;
use rusqlite::{
    hooks::{AuthAction, AuthContext, Authorization},
    types::{Value as Param, ValueRef},
    Connection as Db,
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    io::{self, BufRead, BufReader},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use Value::{Bool, Connection, Decimal, Float, Int, List, Reader, Str};
#[derive(Default)]
pub(super) struct Resources {
    next: u64,
    items: BTreeMap<u64, Resource>,
}
const BINARY_CAP: usize = 64 * 1024;

enum Resource {
    Lines(BufReader<File>),
    Binary(File),
    Csv(Box<csv::Reader<Bounded>>),
    Sql(Db),
}
// Limit bytes fetched during one read_record, including quoted continuations.
struct Bounded {
    file: File,
    available: Cell<usize>,
}
impl Read for Bounded {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.available.get().min(buf.len());
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "CSV record too large",
            ));
        }
        let n = self.file.read(&mut buf[..n])?;
        self.available.set(self.available.get() - n);
        Ok(n)
    }
}
fn record(
    r: &mut csv::Reader<Bounded>,
    row: &mut csv::StringRecord,
    left: &mut Budget,
) -> Result<bool, String> {
    r.get_ref().available.set(CAP + 8192);
    let start = r.position().byte();
    let ok = r.read_record(row).map_err(err)?;
    let bytes = (r.position().byte() - start) as usize;
    charge(left, bytes)?;
    if bytes > CAP || row.len() > 65536 {
        return Err("CSV record exceeds 1 MiB or 65536 fields".into());
    }
    Ok(ok)
}
impl Resources {
    fn add(&mut self, r: Resource) -> Result<Value, String> {
        if self.items.len() >= OPEN_RESOURCES {
            return Err("close an open resource first (limit 32)".into());
        }
        self.next = self.next.checked_add(1).ok_or("resource ID exhausted")?;
        let id = self.next;
        let v = if matches!(r, Resource::Sql(_)) {
            Connection(id)
        } else {
            Reader(id)
        };
        self.items.insert(id, r);
        Ok(v)
    }
}
impl Host {
    pub(super) fn storage(
        &mut self,
        f: F,
        args: &[Value],
        heap: &mut Heap,
        left: &mut Budget,
    ) -> Result<Value, String> {
        if f == Sqlite3Version && args.is_empty() {
            return Ok(Str(rusqlite::version().into()));
        }
        if f.module() == M::Sqlite3 {
            if !self.db {
                return Err(left.fail(Trap::Permission, "requires --allow-db"));
            }
        } else if !self.io {
            return Err(left.fail(Trap::Permission, "requires --allow-io"));
        }
        let res = &mut self.resources;
        let invalid = "invalid or closed resource";
        match (f, args) {
            (PathlibListdir, [Str(path)]) => list_dir(path, heap, left),
            (PathlibMkdir, [Str(path)]) => {
                std::fs::create_dir(path).map_err(err)?;
                Ok(Bool(true))
            }
            (PathlibMakedirs, [Str(path)]) => {
                if path.is_empty() || Path::new(path).components().count() > 256 {
                    return Err("expected a nonempty path with at most 256 components".into());
                }
                std::fs::create_dir_all(path).map_err(err)?;
                Ok(Bool(true))
            }
            (PathlibIsFile, [Str(path)]) => Ok(Bool(Path::new(path).is_file())),
            (PathlibIsDir, [Str(path)]) => Ok(Bool(Path::new(path).is_dir())),
            (PathlibSize, [Str(path)]) => {
                Ok(Int(std::fs::metadata(path).map_err(err)?.len() as i64))
            }
            (IoAppendText, [Str(path), Str(s)]) => {
                File::options()
                    .append(true)
                    .create(true)
                    .open(path)
                    .and_then(|mut w| w.write_all(s.as_bytes()))
                    .map_err(err)?;
                Ok(Int(s.len() as i64))
            }
            (IoOpenLines, [Str(path)]) => res.add(Resource::Lines(BufReader::new(
                File::open(path).map_err(err)?,
            ))),
            (IoOpenBinary, [Str(path)]) => {
                res.add(Resource::Binary(File::open(path).map_err(err)?))
            }
            (IoReadBytes, [Reader(id), Int(n)]) => {
                if !(1..=BINARY_CAP as i64).contains(n) {
                    return Err("binary chunk must be between 1 and 65536 bytes".into());
                }
                let Some(Resource::Binary(file)) = res.items.get_mut(id) else {
                    return Err(invalid.into());
                };
                let result = read_binary(file, *n as usize, heap, left);
                if result.is_err() {
                    res.items.remove(id);
                }
                result
            }
            (IoWriteBytes | IoAppendBytes, [Str(path), Value::Bytes(id)]) => {
                let items = heap.list(*id)?;
                check(items.len(), BINARY_CAP)?;
                charge(left, items.len())?;
                // Validate and charge before opening a potentially destructive writer.
                let data = items
                    .iter()
                    .map(|item| match item {
                        Int(n @ 0..=255) => Ok(*n as u8),
                        _ => Err("invalid byte"),
                    })
                    .collect::<Result<Vec<u8>, _>>()?;
                let mut options = File::options();
                options.create(true);
                if f == IoAppendBytes {
                    options.append(true);
                } else {
                    options.write(true).truncate(true);
                }
                options
                    .open(path)
                    .and_then(|mut file| file.write_all(&data))
                    .map_err(err)?;
                Ok(Int(data.len() as i64))
            }
            (CsvOpen | CsvCount, [Str(path), rest @ ..]) => {
                let delimiter = match rest {
                    [] => b',',
                    [Str(s)]
                        if s.len() == 1 && !matches!(s.as_bytes()[0], b'\r' | b'\n' | b'"') =>
                    {
                        s.as_bytes()[0]
                    }
                    _ => return Err("expected single-byte CSV separator".into()),
                };
                let mut reader = csv::ReaderBuilder::new()
                    .delimiter(delimiter)
                    .has_headers(false)
                    .from_reader(Bounded {
                        file: File::open(path).map_err(err)?,
                        available: Cell::new(0),
                    });
                if f == CsvOpen {
                    return res.add(Resource::Csv(Box::new(reader)));
                }
                let mut row = csv::StringRecord::new();
                let mut n = 0;
                while record(&mut reader, &mut row, left)? {
                    n += 1
                }
                Ok(Int(n))
            }
            (IoReadLines | CsvReadBatch, [Reader(id), Int(n @ 1..=10000)]) => {
                let r = res.items.get_mut(id).ok_or(invalid)?;
                if !matches!(
                    (f, &*r),
                    (CsvReadBatch, Resource::Csv(_)) | (IoReadLines, Resource::Lines(_))
                ) {
                    return Err(invalid.into());
                }
                let result = read_batch(r, *n, heap, left);
                if result.is_err() {
                    res.items.remove(id);
                }
                result
            }
            (Sqlite3Connect, [Str(path)]) => {
                if path != ":memory:" && !self.io {
                    return Err(left.fail(Trap::Permission, "disk database requires --allow-io"));
                }
                if path.is_empty() || path.starts_with("file:") {
                    return Err("expected a SQLite path or :memory:".into());
                }
                if res.items.len() >= OPEN_RESOURCES {
                    return Err("open resource limit".into());
                }
                res.add(Resource::Sql(connect(path)?))
            }
            (IoClose | CsvClose, [Reader(id)]) | (Sqlite3Close, [Connection(id)]) => {
                if !matches!(
                    (f, res.items.get(id)),
                    (IoClose, Some(Resource::Lines(_) | Resource::Binary(_)))
                        | (CsvClose, Some(Resource::Csv(_)))
                        | (Sqlite3Close, Some(Resource::Sql(_)))
                ) {
                    return Err(invalid.into());
                }
                res.items.remove(id);
                Ok(Value::None)
            }
            (_, [Connection(id), rest @ ..]) if f.module() == M::Sqlite3 => {
                let Some(Resource::Sql(db)) = res.items.get_mut(id) else {
                    return Err(invalid.into());
                };
                sql(db, f, rest, heap, left)
            }
            _ => Err(format!("invalid arguments for {}", f.name())),
        }
    }
}
fn connect(path: &str) -> Result<Db, String> {
    use rusqlite::{limits::Limit::*, OpenFlags as Flags};
    let db = Db::open_with_flags(
        path,
        Flags::SQLITE_OPEN_READ_WRITE | Flags::SQLITE_OPEN_CREATE,
    )
    .map_err(err)?;
    db.busy_timeout(Duration::from_secs(2)).map_err(err)?;
    db.execute_batch(
        "PRAGMA temp_store=MEMORY; PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;",
    )
    .map_err(err)?;
    db.set_limit(SQLITE_LIMIT_LENGTH, SQL_BYTES as i32);
    db.set_limit(SQLITE_LIMIT_ATTACHED, 0);
    db.authorizer(Some(authorize));
    Ok(db)
}

fn authorize(ctx: AuthContext<'_>) -> Authorization {
    match ctx.action {
        AuthAction::Attach { .. } | AuthAction::Detach { .. } | AuthAction::Pragma { .. } => {
            Authorization::Deny
        }
        _ => Authorization::Allow,
    }
}

// SQLite classifies statements itself, including comments, CTEs and triggers.
// Only DML and the reads/functions needed by it are allowed during a batch.
// In particular, application SQL cannot release the batch's savepoint.
struct BatchAuthorization<'db>(&'db Db);
impl<'db> BatchAuthorization<'db> {
    fn new(db: &'db Db) -> Self {
        db.authorizer(Some(|ctx: AuthContext<'_>| match ctx.action {
            AuthAction::Insert { .. }
            | AuthAction::Update { .. }
            | AuthAction::Delete { .. }
            | AuthAction::Read { .. }
            | AuthAction::Select
            | AuthAction::Function { .. }
            | AuthAction::Recursive => Authorization::Allow,
            _ => Authorization::Deny,
        }));
        Self(db)
    }
}
impl Drop for BatchAuthorization<'_> {
    fn drop(&mut self) {
        self.0.authorizer(Some(authorize));
    }
}

// Parameter/result conversion and SQLite work share one VM budget. Refreshing
// after conversion prevents a write from using the old, larger allowance and
// committing before its SQL instructions can be charged.
struct SqlMeter<'db> {
    db: &'db Db,
    steps: Arc<AtomicU64>,
    allowance: Arc<AtomicU64>,
    accounted: u64,
}
impl<'db> SqlMeter<'db> {
    fn new(db: &'db Db, left: &Budget) -> Self {
        let steps = Arc::new(AtomicU64::new(0));
        let allowance = Arc::new(AtomicU64::new(left.left.unwrap_or(u64::MAX)));
        let observed = Arc::clone(&steps);
        let allowed = Arc::clone(&allowance);
        let start = Instant::now();
        db.progress_handler(
            SQL_INTERVAL,
            Some(move || {
                let interval = SQL_INTERVAL as u64;
                observed.fetch_add(interval, Ordering::Relaxed) + interval
                    > allowed.load(Ordering::Relaxed)
                    || start.elapsed() > Duration::from_secs(SQL_SECONDS)
            }),
        );
        Self {
            db,
            steps,
            allowance,
            accounted: 0,
        }
    }
    fn refresh(&self, left: &Budget) {
        self.allowance.store(
            left.left
                .map_or(u64::MAX, |n| n.saturating_add(self.accounted)),
            Ordering::Relaxed,
        );
    }
    fn account(&mut self, left: &mut Budget) -> Result<(), String> {
        let steps = self.steps.load(Ordering::Relaxed);
        charge(
            left,
            usize::try_from(steps - self.accounted).map_err(|_| "SQL work count overflow")?,
        )?;
        self.accounted = steps;
        self.refresh(left);
        Ok(())
    }
}
impl Drop for SqlMeter<'_> {
    fn drop(&mut self) {
        // Cleanup/rollback must still work after interruption or an empty budget.
        self.db.progress_handler(0, None::<fn() -> bool>);
    }
}

fn metered<T>(
    db: &Db,
    left: &mut Budget,
    operation: impl FnOnce(&mut SqlMeter<'_>, &mut Budget) -> Result<T, String>,
) -> Result<T, String> {
    let mut meter = SqlMeter::new(db, left);
    let result = operation(&mut meter, left);
    meter.account(left)?;
    result
}

fn statement<'db>(db: &'db Db, text: &str) -> Result<rusqlite::Statement<'db>, String> {
    let mut batch = rusqlite::Batch::new(db, text);
    let stmt = batch.next().map_err(err)?.ok_or("empty SQL")?;
    if batch.next().map_err(err)?.is_some() {
        return Err("one SQL statement per call".into());
    }
    Ok(stmt)
}

fn parameter_bytes(bytes: &mut usize, n: usize, left: &mut Budget) -> Result<(), String> {
    *bytes = bytes.checked_add(n).ok_or("SQL parameter size overflow")?;
    check(*bytes, SQL_BYTES)?;
    charge(left, n)
}

fn parameters(
    values: &[Value],
    width: usize,
    heap: &Heap,
    bytes: &mut usize,
    left: &mut Budget,
) -> Result<Vec<Param>, String> {
    if width != values.len() {
        return Err("SQL parameter count mismatch".into());
    }
    let mut params = Vec::with_capacity(values.len());
    for value in values {
        params.push(match value {
            Value::None => Param::Null,
            Int(n) => Param::Integer(*n),
            Bool(b) => Param::Integer(*b as i64),
            Float(x) if x.is_finite() => Param::Real(*x),
            Value::Bytes(id) => {
                let items = heap.list(*id)?;
                parameter_bytes(bytes, items.len(), left)?;
                let blob = items
                    .iter()
                    .map(|item| match item {
                        Int(n @ 0..=255) => Ok(*n as u8),
                        _ => Err("invalid byte"),
                    })
                    .collect::<Result<Vec<u8>, _>>()?;
                Param::Blob(blob)
            }
            Decimal(x) => {
                let text = x.to_string();
                parameter_bytes(bytes, text.len(), left)?;
                Param::Text(text)
            }
            Str(text) => {
                parameter_bytes(bytes, text.len(), left)?;
                Param::Text(text.clone())
            }
            _ => return Err("unsupported SQL parameter".into()),
        });
    }
    Ok(params)
}

fn execute_many(
    db: &mut Db,
    text: &str,
    batches: &[Value],
    heap: &Heap,
    left: &mut Budget,
) -> Result<Value, String> {
    if batches.len() > SQL_ROWS {
        return Err("SQL batch exceeds 10000 parameter sets".into());
    }
    charge(left, batches.len())?;
    let outer = !db.is_autocommit();
    let mut savepoint = db.savepoint().map_err(err)?;
    let result = metered(&savepoint, left, |meter, left| {
        let _authorization = BatchAuthorization::new(&savepoint);
        let mut stmt = statement(&savepoint, text)?;
        if stmt.readonly() || stmt.column_count() != 0 {
            return Err("executemany requires one DML statement without returned rows".into());
        }
        meter.account(left)?;
        // Validate every set and charge its conversion before the first write.
        let mut converted = Vec::with_capacity(batches.len());
        let (mut bytes, mut cells) = (0, 0usize);
        for row in batches {
            let List(id) = row else {
                return Err("expected a list for each SQL parameter set".into());
            };
            let values = heap.list(*id)?;
            cells = cells
                .checked_add(values.len())
                .ok_or("SQL batch size overflow")?;
            if cells > SQL_CELLS {
                return Err("SQL batch exceeds 100000 parameter cells".into());
            }
            charge(left, values.len())?;
            converted.push(parameters(
                values,
                stmt.parameter_count(),
                heap,
                &mut bytes,
                left,
            )?);
        }
        meter.refresh(left);
        let mut changed = 0i64;
        for row in &converted {
            let result = stmt.execute(rusqlite::params_from_iter(row)).map_err(err);
            meter.account(left)?;
            changed = changed
                .checked_add(i64::try_from(result?).map_err(|_| "SQL row count overflow")?)
                .ok_or("SQL row count overflow")?;
        }
        Ok(changed)
    });
    // The meter and temporary authorizer have both been removed before release
    // or rollback. Ordinary constraint errors roll back only this savepoint.
    match result {
        Ok(changed) => {
            savepoint.commit().map_err(err)?;
            Ok(Int(changed))
        }
        Err(error) => {
            if savepoint.is_autocommit() {
                // SQLITE_INTERRUPT / ON CONFLICT ROLLBACK can end the complete
                // transaction inside SQLite before we regain control.
                savepoint.set_drop_behavior(rusqlite::DropBehavior::Ignore);
                if outer {
                    return Err(format!(
                        "{error}; SQLite rolled back the enclosing transaction"
                    ));
                }
            } else if let Err(cleanup) = savepoint.finish() {
                return Err(format!("{error}; batch rollback failed: {cleanup}"));
            }
            Err(error)
        }
    }
}
fn sql(
    db: &mut Db,
    f: F,
    args: &[Value],
    heap: &mut Heap,
    left: &mut Budget,
) -> Result<Value, String> {
    match (f, args) {
        (Sqlite3Begin | Sqlite3Commit | Sqlite3Rollback, []) => metered(db, left, |_, _| {
            db.execute(
                match f {
                    Sqlite3Begin => "BEGIN",
                    Sqlite3Commit => "COMMIT",
                    _ => "ROLLBACK",
                },
                [],
            )
            .map_err(err)?;
            Ok(Value::None)
        }),
        (Sqlite3InTransaction, []) => Ok(Bool(!db.is_autocommit())),
        (Sqlite3Changes, []) => Ok(Int(db.changes() as i64)),
        (Sqlite3LastInsertId, []) => Ok(Int(db.last_insert_rowid())),
        (Sqlite3ExecuteMany, [Str(text), List(id)]) => {
            execute_many(db, text, heap.list(*id)?, heap, left)
        }
        (Sqlite3Query | Sqlite3Execute | Sqlite3QueryLimited, [Str(text), tail @ ..]) => {
            let (values, row_limit): (&[Value], Option<usize>) = match (f, tail) {
                (Sqlite3QueryLimited, [List(id), Int(limit)])
                    if (1..=SQL_ROWS as i64).contains(limit) =>
                {
                    (heap.list(*id)?, Some(*limit as usize))
                }
                (Sqlite3QueryLimited, _) => {
                    return Err("expected parameter list and row limit 1..10000".into());
                }
                (_, []) => (&[][..], None),
                (_, [List(id)]) => (heap.list(*id)?, None),
                _ => return Err("expected SQL parameter list".into()),
            };
            let mut bytes = 0;
            // Convert before borrowing the heap mutably to materialize rows.
            let params = parameters(values, values.len(), heap, &mut bytes, left)?;
            metered(db, left, |meter, left| {
                let mut stmt = statement(db, text)?;
                if stmt.parameter_count() != params.len() {
                    return Err("SQL parameter count mismatch".into());
                }
                let width = stmt.column_count();
                let params = rusqlite::params_from_iter(params);
                if f == Sqlite3Execute && width == 0 {
                    return Ok(Int(stmt.execute(params).map_err(err)? as i64));
                }
                if f == Sqlite3Execute || !stmt.readonly() || width == 0 {
                    return Err("use query for SELECT and execute for writes".into());
                }
                let mut blob_bytes = 0;
                let mut rows = stmt.query(params).map_err(err)?;
                let mut out = vec![];
                loop {
                    if row_limit.is_some_and(|limit| out.len() >= limit) {
                        break;
                    }
                    let next = rows.next().map_err(err);
                    meter.account(left)?;
                    let Some(row) = next? else { break };
                    if out.len() >= SQL_ROWS || (out.len() + 1) * width > SQL_CELLS {
                        return Err("SQL result too large, use LIMIT".into());
                    }
                    charge(left, width)?;
                    let mut fields = Vec::with_capacity(width);
                    for i in 0..width {
                        fields.push(match row.get_ref(i).map_err(err)? {
                            ValueRef::Null => Value::None,
                            ValueRef::Integer(x) => Int(x),
                            ValueRef::Real(x) if x.is_finite() => Float(x),
                            ValueRef::Blob(s) => {
                                blob_bytes += s.len();
                                check(blob_bytes, SQL_BLOB_BYTES)?;
                                charge(left, s.len())?;
                                heap.new_bytes(s)
                            }
                            ValueRef::Text(s) => {
                                parameter_bytes(&mut bytes, s.len(), left)?;
                                Str(std::str::from_utf8(s).map_err(err)?.into())
                            }
                            _ => return Err("unsupported SQL value (nonfinite number)".into()),
                        });
                    }
                    out.push(heap.new_list(fields));
                    meter.refresh(left);
                }
                Ok(heap.new_list(out))
            })
        }
        _ => Err(format!("invalid arguments for {}", f.name())),
    }
}

// The chunk limit bounds the native buffer and the current per-byte VM representation.
fn read_binary(
    file: &mut File,
    n: usize,
    heap: &mut Heap,
    left: &mut Budget,
) -> Result<Value, String> {
    let mut data = Vec::with_capacity(n);
    file.take(n as u64).read_to_end(&mut data).map_err(err)?;
    charge(left, data.len())?;
    Ok(heap.new_bytes(&data))
}

// A failed read invalidates the handle so a partial record cannot become the next row.
fn read_batch(
    r: &mut Resource,
    n: i64,
    heap: &mut Heap,
    left: &mut Budget,
) -> Result<Value, String> {
    let mut out = vec![];
    let mut size = 0;
    let mut cells = 0;
    let mut row = csv::StringRecord::new();

    for _ in 0..n {
        match r {
            Resource::Lines(reader) => {
                let mut line = String::new();
                let len = reader
                    .take(CAP as u64 + 1)
                    .read_line(&mut line)
                    .map_err(err)?;
                if len == 0 {
                    break;
                }
                check(len, CAP)?;
                charge(left, len)?;
                size += len;
                if line.ends_with('\n') {
                    line.pop();
                    if line.ends_with('\r') {
                        line.pop();
                    }
                }
                out.push(Str(line))
            }
            Resource::Csv(reader) => {
                if !record(reader, &mut row, left)? {
                    break;
                }
                size += row.as_slice().len();
                cells += row.len();
                out.push(heap.new_list(row.iter().map(|x| Str(x.into())).collect()))
            }
            Resource::Binary(_) | Resource::Sql(_) => return Err("expected text reader".into()),
        }
        if size >= CAP || cells >= 65536 {
            break;
        }
    }
    Ok(heap.new_list(out))
}

fn list_dir(path: &str, heap: &mut Heap, left: &mut Budget) -> Result<Value, String> {
    let mut names = Vec::new();
    let mut size = 0;
    for entry in std::fs::read_dir(path).map_err(err)? {
        if names.len() == 65536 {
            return Err("directory exceeds 65536 entries".into());
        }
        let name = entry
            .map_err(err)?
            .file_name()
            .into_string()
            .map_err(|_| "directory entry is not UTF-8")?;
        charge(left, name.len() + 1)?;
        size += name.len();
        check(size, CAP)?;
        names.push(name);
    }
    names.sort_unstable();
    Ok(heap.new_list(names.into_iter().map(Str).collect()))
}
