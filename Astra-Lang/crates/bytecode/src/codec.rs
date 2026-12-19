//! ASTC v9 uses a fixed eight-byte signature followed by a little-endian
//! payload length and a UTF-8, Serde-tagged bytecode program.
use super::{verify, Program};
const LEGACY: &[u8; 8] = b"ASTC\x01\x00\x00\x00";
const V2: &[u8; 8] = b"ASTC\x02\x00\x00\x00";
const MAGIC: &[u8; 8] = b"ASTC\x09\x00\x00\x00";
const V8: &[u8; 8] = b"ASTC\x08\x00\x00\x00";
const V7: &[u8; 8] = b"ASTC\x07\x00\x00\x00";
const V6: &[u8; 8] = b"ASTC\x06\x00\x00\x00";
const V5: &[u8; 8] = b"ASTC\x05\x00\x00\x00";
const V4: &[u8; 8] = b"ASTC\x04\x00\x00\x00";
const V3: &[u8; 8] = b"ASTC\x03\x00\x00\x00";
pub const MAX_IMAGE: usize = 8 * 1024 * 1024;
pub fn encode(program: &Program) -> Result<Vec<u8>, String> {
    verify(program).map_err(|e| e.to_string())?;
    let data = serde_json::to_vec(program).map_err(|e| e.to_string())?;
    if data.len() > MAX_IMAGE - 12 {
        return Err("bytecode too large".into());
    }
    let mut result = MAGIC.to_vec();
    result.extend((data.len() as u32).to_le_bytes());
    result.extend(data);
    Ok(result)
}
pub fn decode(data: &[u8]) -> Result<Program, String> {
    if data.len() > MAX_IMAGE
        || data.len() < 12
        || (!data.starts_with(MAGIC)
            && !data.starts_with(V8)
            && !data.starts_with(V7)
            && !data.starts_with(V6)
            && !data.starts_with(V5)
            && !data.starts_with(V4)
            && !data.starts_with(V3)
            && !data.starts_with(LEGACY)
            && !data.starts_with(V2))
    {
        return Err("bad ASTC size, signature or version".into());
    }
    let size = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    if size != data.len() - 12 {
        return Err("invalid ASTC length".into());
    }
    let program: Program =
        serde_json::from_slice(&data[12..]).map_err(|e| format!("invalid ASTC payload: {e}"))?;
    verify(&program).map_err(|e| e.to_string())?;
    Ok(program)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Instruction, Location, Op};
    #[test]
    fn rejects_corruption_and_invalid_programs() {
        let mut p = Program::default();
        p.code.push(Instruction {
            op: Op::Halt,
            location: Location { line: 1, column: 1 },
        });
        let mut bytes = encode(&p).unwrap();
        assert_eq!(encode(&decode(&bytes).unwrap()).unwrap(), bytes);
        for n in 0..bytes.len() {
            assert!(decode(&bytes[..n]).is_err());
        }
        bytes[4] = 1;
        assert!(decode(&bytes).is_ok());
        bytes[4] = 2;
        assert!(decode(&bytes).is_ok());
        bytes[4] = 3;
        assert!(decode(&bytes).is_ok());
        bytes[4] = 4;
        assert!(decode(&bytes).is_ok());
        bytes[4] = 5;
        assert!(decode(&bytes).is_ok());
        bytes[4] = 6;
        assert!(decode(&bytes).is_ok());
        bytes[4] = 7;
        assert!(decode(&bytes).is_ok());
        bytes[4] = 8;
        assert!(decode(&bytes).is_ok());
        bytes[4] = 10;
        assert!(decode(&bytes).is_err());
        bytes[4] = 1;
        bytes.push(0);
        assert!(decode(&bytes).is_err());
        p.code[0].op = Op::Jump(1);
        let data = serde_json::to_vec(&p).unwrap();
        bytes.truncate(8);
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
        assert!(decode(&bytes).unwrap_err().contains("jump"));
    }
}
