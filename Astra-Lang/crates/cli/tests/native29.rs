use astra_bytecode::{decode, encode};
use astra_compiler::compile_mode;
use astra_vm::Vm;
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    time::Duration,
};

fn run(src: &str, io: bool, db: bool, net: bool) -> Result<String, String> {
    let ast = astra_syntax::parse(src).map_err(|e| e.to_string())?;
    let p = compile_mode(&ast, &Default::default(), true).map_err(|e| e.to_string())?;
    let p = decode(&encode(&p)?)?;
    let mut out = vec![];
    Vm::new(&p)
        .with_host(io, false, vec![])
        .with_services(net, db, None)
        .run(&mut out)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}
fn pure(src: &str) -> Result<String, String> {
    run(src, false, false, false)
}
#[test]
fn decimals() {
    assert_eq!(
        pure(
            r#"import decimal as d
x: Decimal = d.Decimal("0.1")
print(x + d.Decimal("0.2"), d.abs(-x), d.round(d.Decimal("2.345"),2))
print(x * 10 == 1, 2 / x > 19, d.Decimal(5) - 3)"#
        )
        .unwrap(),
        "0.3 0.1 2.34\nTrue True 2\n"
    );
    for expr in [
        "d.Decimal(1.2)",
        "d.Decimal('1') + 0.2",
        "d.Decimal('79228162514264337593543950335')+1",
    ] {
        assert!(pure(&format!("import decimal as d\nprint({expr})")).is_err())
    }
}
#[test]
fn nested() {
    assert_eq!(pure("x:list[dict[str,Optional[Union[int,str]]]]=[{'a':None},{'b':'ok'}]\ny:tuple[int]=tuple([1])\nz:set[int]=set([1])\nprint(x[1]['b'],y[0],len(z))").unwrap(),"ok 1 1\n");
    assert!(pure("a=[['x']]\nx:list[list[int]]=a")
        .unwrap_err()
        .contains("entry"));
    assert!(pure("x:Union[str,Optional[int]]=1.5").is_err());
    assert!(pure("x:list[list[list[list[list[list[list[list[list[int]]]]]]]]]=[]").is_err());
}
#[test]
fn arithmetic_recovery() {
    assert_eq!(
        pure("x=9223372036854775807\ntry:\n    print(x+1)\nexcept OverflowError:\n    print(42)")
            .unwrap(),
        "42\n"
    );
}
#[test]
fn crypto() {
    assert_eq!(pure(r#"import secrets
import hashlib
import hmac
import base64
import uuid
print(hashlib.sha256("abc"),len(hashlib.sha512("abc")))
t=hmac.sha256("key","The quick brown fox jumps over the lazy dog")
print(t,hmac.verify_sha256("key","bad",t),hmac.verify_sha256("k","a","é"))
print(len(secrets.token_hex(16)),len(secrets.token_urlsafe(16)),secrets.compare_digest("ab","ab"),secrets.compare_digest("ab","ba"),len(uuid.uuid4()))
print(base64.decode(base64.encode("ação")))"#).unwrap(),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad 128\nf7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8 False False\n32 22 True False 36\nação\n");
    assert!(pure("import secrets\nsecrets.token_hex(0)").is_err());
}
#[test]
fn calendar_ip() {
    assert_eq!(pure("import calendar as c\nimport ipaddress as i\nprint(c.isleap(1900),c.days_in_month(2000,2),i.normalize('0:0:0:0:0:0:0:1'),i.is_loopback('127.0.0.1'),i.is_ipv4('x'),i.is_ipv6('::1'))").unwrap(),"False 29 ::1 True False True\n");
}
#[test]
fn permissions() {
    for (src, flag) in [
        ("import sqlite3\nsqlite3.connect(':memory:')", "--allow-db"),
        (
            "import http\nhttp.get('https://example.org')",
            "--allow-net",
        ),
        ("import csv\ncsv.count('x')", "--allow-io"),
        ("import hashlib\nhashlib.sha256_file('x')", "--allow-io"),
    ] {
        assert!(pure(src).unwrap_err().contains(flag))
    }
    assert!(
        run("import sqlite3\nsqlite3.connect('x')", false, true, false)
            .unwrap_err()
            .contains("--allow-io")
    );
    for (url, expected) in [
        ("http://example.org", "HTTPS"),
        ("https://user@host/", "HTTPS"),
        ("file:///tmp/x", "invalid URL"),
    ] {
        assert!(run(
            &format!("import http\nhttp.get('{url}')"),
            false,
            false,
            true
        )
        .unwrap_err()
        .contains(expected))
    }
}
fn sql(src: &str) -> Result<String, String> {
    run(
        &format!("import sqlite3 as db\nc:connection=db.connect(':memory:')\n{src}"),
        false,
        true,
        false,
    )
}
#[test]
fn transactions() {
    assert_eq!(
        sql(r#"import decimal as d
db.execute(c,"create table t(k text,v text)")
db.begin(c)
db.execute(c,"insert into t values(?,?)",["O'Brien",d.Decimal("19.90")])
print(db.changes(c),db.last_insert_id(c))
db.commit(c)
db.begin(c)
db.execute(c,"delete from t")
db.rollback(c)
r=db.query(c,"select k,v,?,? from t where k=?", [None,1.25,"O'Brien"])
print(r[0][0],r[0][1],r[0][2],r[0][3])
db.close(c)
try:
    db.query(c,"select 1")
except DatabaseError:
    print("closed")"#)
        .unwrap(),
        "1 1\nO'Brien 19.90 None 1.25\nclosed\n"
    );
}
#[test]
fn database_limits() {
    for stmt in ["db.execute(c,\"ATTACH ':memory:' AS other\")","db.query(c,'PRAGMA database_list')","db.query(c,'SELECT 1; SELECT 2')","db.query(c,'SELECT ?')","db.query(c,'CREATE TABLE t(x)')","db.query(c,'with recursive t(x) as (values(1) union all select x+1 from t where x<10001) select x from t')"]{assert!(sql(stmt).is_err(),"{stmt}")}
}
#[test]
fn file_roundtrip() {
    let path = std::env::temp_dir().join(format!("astra-{}-29.csv", std::process::id()));
    fs::write(&path, "0123456789,abc\n".repeat(90000)).unwrap();
    let src = format!(
        r#"import io
import csv
import pathlib as p
import hashlib
s={path:?}
print(len(csv.loads(io.read_text(s))),csv.count(s),p.is_file(s),p.is_dir(s),p.size(s),len(hashlib.sha256_file(s)))
io.write_text(s,'1;"a\nb"\n')
io.append_text(s,'2;c\n')
r:reader=csv.open(s,';')
print(csv.count(s,';'),csv.read_batch(r,1)[0][1],len(csv.read_batch(r,3)),len(csv.read_batch(r,2)))
csv.close(r)
h=io.open_lines(s)
print(len(io.read_lines(h,10)))
io.close(h)"#
    );
    let result = run(&src, true, false, false);
    fs::remove_file(path).unwrap();
    assert_eq!(
        result.unwrap(),
        "90000 90000 True False 1350000 64\n2 a\nb 1 0\n3\n"
    )
}
#[test]
fn http_loopback() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let thread = std::thread::spawn(move || {
        for method in ["GET", "POST"] {
            let (mut stream, _) = server.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut buf = [0u8; 4096];
            let mut data = vec![];
            loop {
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0);
                data.extend_from_slice(&buf[..n]);
                if data.ends_with(if method == "GET" { b"\r\n\r\n" } else { b"{}" }) {
                    break;
                }
            }
            assert!(data.starts_with(method.as_bytes()));
            stream
                .write_all(
                    b"HTTP/1.1 201 Created\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                )
                .unwrap();
        }
    });
    let src=format!("import http\nprint(http.get('http://{addr}/')['status'], http.post_json('http://{addr}/','{{}}')['body'])");
    assert_eq!(run(&src, false, false, true).unwrap(), "201 ok\n");
    thread.join().unwrap()
}
#[test]
fn disk_blob() {
    let path = std::env::temp_dir().join(format!("astra-{}-29.sqlite", std::process::id()));
    let src = format!(
        r#"import sqlite3 as db
p={path:?}
c=db.connect(p)
db.execute(c,'create table t(x blob)')
db.execute(c,'insert into t values(?)',[bytes([0,255])])
db.close(c)
c=db.connect(p)
print(db.query(c,'select x from t')[0][0][1])
db.close(c)"#
    );
    let result = run(&src, true, true, false);
    fs::remove_file(path).unwrap();
    assert_eq!(result.unwrap(), "255\n")
}
#[test]
fn file_limits_cli() {
    let path = std::env::temp_dir().join(format!("astra-{}-29.astra", std::process::id()));
    let data = path.with_extension("txt");
    fs::write(&data, "abcd").unwrap();
    fs::write(&path, format!("import io\nprint(io.read_text({data:?}))")).unwrap();
    for (limit, ok) in [
        ("0", false),
        ("3", false),
        ("4", true),
        ("268435457", false),
    ] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_astra"))
            .arg("run")
            .arg(&path)
            .args(["--allow-io", "--max-file-bytes", limit])
            .output()
            .unwrap();
        assert_eq!(out.status.success(), ok, "{out:?}")
    }
    fs::remove_file(path).unwrap();
    fs::remove_file(data).unwrap()
}
#[test]
fn sqlite_budget() {
    let src="import sqlite3 as db\nc=db.connect(':memory:')\ndb.query(c,'WITH RECURSIVE t(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM t WHERE x<100000) SELECT sum(x) FROM t')";
    let p = compile_mode(
        &astra_syntax::parse(src).unwrap(),
        &Default::default(),
        true,
    )
    .unwrap();
    let err = Vm::new(&p)
        .with_services(false, true, None)
        .with_step_limit(5000)
        .run(&mut vec![])
        .unwrap_err();
    assert!(err.to_string().contains("step limit"));
}
#[test]
fn oversized_record_invalidates_reader() {
    let path = std::env::temp_dir().join(format!("astra-{}-29-big.csv", std::process::id()));
    fs::write(&path, format!("{}\nend\n", "a".repeat(1048577))).unwrap();
    for (module, open, read) in [
        ("io", "open_lines", "read_lines"),
        ("csv", "open", "read_batch"),
    ] {
        let src=format!("import {module} as m\nr=m.{open}({path:?})\ntry:\n    m.{read}(r,1)\nexcept OSError:\n    print('large')\nm.{read}(r,1)");
        let result = run(&src, true, false, false).unwrap_err();
        assert!(result.contains("closed resource"), "{result}");
    }
    fs::remove_file(path).unwrap()
}
