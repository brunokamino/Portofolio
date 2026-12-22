use super::*;
use astra_bytecode::NativeModule as M;
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256, Sha512};
use std::{net::IpAddr, time::Duration};
use subtle::ConstantTimeEq;
use Value::{Bool, Decimal, Int, Str};
fn random(n: usize) -> Result<Vec<u8>, String> {
    let mut data = vec![0; n];
    getrandom::getrandom(&mut data).map_err(err)?;
    Ok(data)
}
fn hex(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(data.len() * 2);
    for b in data {
        write!(&mut out, "{b:02x}").unwrap()
    }
    out
}
fn tag(s: &str) -> Result<[u8; 32], String> {
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("expected SHA256 hex tag".into());
    }
    let mut data = [0; 32];
    for (i, b) in data.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(err)?
    }
    Ok(data)
}
impl Host {
    pub(super) fn service(
        &mut self,
        f: F,
        args: &[Value],
        heap: &mut Heap,
        left: &mut Budget,
    ) -> Result<Value, String> {
        if matches!(f.module(), M::Io | M::Pathlib | M::Csv | M::Sqlite3) {
            return self.storage(f, args, heap, left);
        }
        if f.module() == M::Http {
            if !self.net {
                return Err(left.fail(Trap::Permission, "requires --allow-net"));
            }
            return request(f, args, heap, left);
        }
        Ok(match (f, args) {
            (DecimalDecimal, [Str(s)]) => {
                Decimal(rust_decimal::Decimal::from_str_exact(s).map_err(err)?)
            }
            (DecimalDecimal, [Int(n)]) => Decimal((*n).into()),
            (DecimalAbs, [Decimal(d)]) => Decimal(d.abs()),
            (DecimalRound, [Decimal(d), Int(n @ 0..=28)]) => Decimal(d.round_dp_with_strategy(
                *n as u32,
                rust_decimal::RoundingStrategy::MidpointNearestEven,
            )),
            (HashlibSha256, [Str(s)]) => Str(hex(&Sha256::digest(s.as_bytes()))),
            (HashlibSha512, [Str(s)]) => Str(hex(&Sha512::digest(s.as_bytes()))),
            (HashlibSha256File, [Str(path)]) => {
                if !self.io {
                    return Err(left.fail(Trap::Permission, "requires --allow-io"));
                }
                let mut file = File::open(path).map_err(err)?;
                let mut hash = Sha256::new();
                let mut buf = vec![0; 65536];
                loop {
                    let n = file.read(&mut buf).map_err(err)?;
                    if n == 0 {
                        break;
                    }
                    charge(left, n)?;
                    hash.update(&buf[..n])
                }
                Str(hex(&hash.finalize()))
            }
            (HmacSha256 | HmacVerifySha256, [Str(key), Str(s), rest @ ..]) => {
                let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).map_err(err)?;
                mac.update(s.as_bytes());
                match (f, rest) {
                    (HmacSha256, []) => Str(hex(&mac.finalize().into_bytes())),
                    (HmacVerifySha256, [Str(t)]) => {
                        Bool(tag(t).is_ok_and(|x| mac.verify_slice(&x).is_ok()))
                    }
                    _ => return Err("invalid HMAC arguments".into()),
                }
            }
            (SecretsCompareDigest, [Str(a), Str(b)]) => {
                Bool(a.as_bytes().ct_eq(b.as_bytes()).into())
            }
            (SecretsTokenHex | SecretsTokenUrlsafe, [Int(n @ 1..=4096)]) => {
                let data = random(*n as usize)?;
                Str(if f == SecretsTokenHex {
                    hex(&data)
                } else {
                    URL_SAFE_NO_PAD.encode(data)
                })
            }
            (Base64Encode, [Str(s)]) => Str(STANDARD.encode(s)),
            (Base64Decode, [Str(s)]) => {
                Str(String::from_utf8(STANDARD.decode(s).map_err(err)?).map_err(err)?)
            }
            (UuidUuid4, []) => {
                let mut b = random(16)?;
                b[6] = (b[6] & 15) | 64;
                b[8] = (b[8] & 63) | 128;
                let h = hex(&b);
                Str(format!(
                    "{}-{}-{}-{}-{}",
                    &h[..8],
                    &h[8..12],
                    &h[12..16],
                    &h[16..20],
                    &h[20..]
                ))
            }
            (IpaddressIsIpv4, [Str(s)]) => Bool(s.parse::<std::net::Ipv4Addr>().is_ok()),
            (IpaddressIsIpv6, [Str(s)]) => Bool(s.parse::<std::net::Ipv6Addr>().is_ok()),
            (IpaddressIsLoopback, [Str(s)]) => {
                Bool(s.parse::<IpAddr>().map_err(err)?.is_loopback())
            }
            (IpaddressNormalize, [Str(s)]) => Str(s.parse::<IpAddr>().map_err(err)?.to_string()),
            (CalendarIsleap, [Int(y)]) => {
                Bool(time::util::is_leap_year(i32::try_from(*y).map_err(err)?))
            }
            (CalendarDaysInMonth, [Int(y), Int(m @ 1..=12)]) => {
                Int(time::util::days_in_year_month(
                    i32::try_from(*y).map_err(err)?,
                    time::Month::try_from(*m as u8).map_err(err)?,
                ) as i64)
            }
            _ => return Err(format!("invalid arguments for {}", f.name())),
        })
    }
}
fn request(f: F, args: &[Value], heap: &mut Heap, left: &mut Budget) -> Result<Value, String> {
    let (url, data) = match (f, args) {
        (HttpGet, [Str(s)]) => (s, None),
        (HttpPostJson, [Str(s), Str(data)]) => (s, Some(data)),
        _ => return Err("expected URL and optional JSON text".into()),
    };
    let uri = url.parse::<ureq::http::Uri>().map_err(|_| "invalid URL")?;
    if uri.host().is_none()
        || uri.authority().is_some_and(|s| s.as_str().contains('@'))
        || !(uri.scheme_str() == Some("https")
            || uri.scheme_str() == Some("http")
                && matches!(uri.host(), Some("127.0.0.1" | "[::1]")))
    {
        return Err("expected HTTPS or loopback HTTP without userinfo".into());
    }
    if let Some(body) = data {
        astra_stdlib::json::loads(body).map_err(|_| "invalid JSON body")?;
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .new_agent();
    let mut response = if let Some(body) = data {
        agent
            .post(url)
            .header("Content-Type", "application/json")
            .send(body.as_str())
    } else {
        agent.get(url).call()
    }
    .map_err(|_| "HTTP request failed")?;
    let status = response.status().as_u16();
    let mut body = String::new();
    response
        .body_mut()
        .as_reader()
        .take(CAP as u64 + 1)
        .read_to_string(&mut body)
        .map_err(|_| "invalid HTTP response")?;
    check(body.len(), CAP)?;
    charge(left, body.len())?;
    heap.new_dict(vec![
        Str("status".into()),
        Int(status as i64),
        Str("body".into()),
        Str(body),
    ])
}
