//! Bounded hash joins. VM rows stay rooted by the call arguments until return.
use super::{Dictionary, Heap, Key, Object, Value};
use crate::native::charge;
use astra_bytecode::NativeFunction;
use std::collections::HashMap;

const ROW_LIMIT: usize = 100_000;
const KEY_BYTES: usize = 8 * 1024 * 1024;

#[derive(PartialEq, Eq, Hash)]
enum JoinKey {
    One(Key),
    Many(Vec<Key>),
}

impl Heap {
    fn join_fields(
        &self,
        value: &Value,
        bytes: &mut usize,
        budget: &mut Option<u64>,
    ) -> Result<Vec<Key>, String> {
        let values = match value {
            Value::List(id) | Value::Tuple(id) => self.list(*id)?,
            _ => std::slice::from_ref(value),
        };
        if values.is_empty() || values.len() > 8 {
            return Err("join requires between 1 and 8 key fields".into());
        }
        values
            .iter()
            .map(|value| {
                if let Value::Str(text) = value {
                    *bytes = bytes
                        .checked_add(text.len())
                        .ok_or("join field bytes overflow")?;
                    if *bytes > KEY_BYTES {
                        return Err("join field names exceed 8 MiB".into());
                    }
                    charge(budget, text.len())?;
                }
                Key::new(value.clone())
            })
            .collect()
    }

    fn join_rows(&self, value: &Value) -> Result<Vec<usize>, String> {
        let (Value::List(id) | Value::Tuple(id)) = value else {
            return Err("join expects lists or tuples of dictionaries".into());
        };
        let rows = self.list(*id)?;
        if rows.len() > ROW_LIMIT {
            return Err("join input exceeds 100000 rows".into());
        }
        rows.iter()
            .map(|v| match v {
                Value::Dict(id) => Ok(*id),
                _ => Err("join expects dictionary rows".into()),
            })
            .collect()
    }

    fn join_key(
        &self,
        row: usize,
        fields: &[Key],
        bytes: &mut usize,
        budget: &mut Option<u64>,
    ) -> Result<Option<JoinKey>, String> {
        let record = self.dict(row)?;
        let mut values = Vec::with_capacity(if fields.len() > 1 { fields.len() } else { 0 });
        let mut missing = false;
        let mut single = None;
        for field in fields {
            // Looking up a long field name hashes or compares its bytes for
            // every row, even when all input rows reference the same Dict.
            let lookup = match field {
                Key::Str(name) => name.len().saturating_add(1),
                _ => 1,
            };
            charge(budget, lookup)?;
            let value = record
                .get(field)
                .ok_or_else(|| format!("missing join field {}", field.value()))?;
            if let Value::Str(text) = value {
                *bytes = bytes
                    .checked_add(text.len())
                    .ok_or("join key bytes overflow")?;
                if *bytes > KEY_BYTES {
                    return Err("join keys exceed 8 MiB".into());
                }
                charge(budget, text.len())?;
            }
            let key = Key::new(value.clone())?;
            missing |= matches!(key, Key::None);
            if fields.len() == 1 {
                single = Some(key);
            } else {
                values.push(key);
            }
        }
        if missing {
            Ok(None)
        } else if let Some(key) = single {
            Ok(Some(JoinKey::One(key)))
        } else {
            Ok(Some(JoinKey::Many(values)))
        }
    }

    pub(crate) fn astradata(
        &mut self,
        function: NativeFunction,
        args: &[Value],
        budget: &mut Option<u64>,
    ) -> Result<Value, String> {
        if function != NativeFunction::DataJoin || !(4..=6).contains(&args.len()) {
            return Err(
                "join expects left, right, left_key, right_key, optional how and limit".into(),
            );
        }
        let how = match args.get(4) {
            None => "inner",
            Some(Value::Str(mode)) if matches!(mode.as_str(), "inner" | "left") => mode,
            _ => return Err("expected inner or left".into()),
        };
        let limit = match args.get(5) {
            None => ROW_LIMIT,
            Some(Value::Int(n)) if (1..=ROW_LIMIT as i64).contains(n) => *n as usize,
            _ => return Err("invalid join limit".into()),
        };
        let mut field_bytes = 0;
        let left_fields = self.join_fields(&args[2], &mut field_bytes, budget)?;
        let right_fields = self.join_fields(&args[3], &mut field_bytes, budget)?;
        if left_fields.len() != right_fields.len() {
            return Err("join keys must have the same number of fields".into());
        }
        let left = self.join_rows(&args[0])?;
        let right = self.join_rows(&args[1])?;
        charge(budget, left.len() + right.len())?;
        let mut bytes = 0;
        let mut index: HashMap<JoinKey, Vec<usize>> = HashMap::new();
        for row in right {
            if let Some(key) = self.join_key(row, &right_fields, &mut bytes, budget)? {
                if !left.is_empty() {
                    index.entry(key).or_default().push(row);
                }
            }
        }
        let mut pairs = Vec::with_capacity(left.len().min(limit));
        for row in left {
            let key = self.join_key(row, &left_fields, &mut bytes, budget)?;
            let matches = key.as_ref().and_then(|k| index.get(k));
            let count = matches.map_or(usize::from(how == "left"), Vec::len);
            if count > limit - pairs.len() {
                return Err("join result exceeds limit".into());
            }
            charge(budget, count.saturating_mul(4))?;
            if let Some(matches) = matches {
                pairs.extend(matches.iter().map(|other| (row, Some(*other))));
            } else if how == "left" {
                pairs.push((row, None));
            }
        }
        // Materialize only after validation, output bounds and work charging.
        // Resolved pairs contain row IDs, so release the index before output
        // allocation rather than keeping both representations at their peak.
        drop(index);
        drop(left_fields);
        drop(right_fields);
        let mut result = Vec::with_capacity(pairs.len());
        for (left, right) in pairs {
            let mut record = Dictionary::default();
            record.set(Key::Str("left".into()), Value::Dict(left));
            record.set(
                Key::Str("right".into()),
                right.map_or(Value::None, Value::Dict),
            );
            result.push(Value::Dict(self.allocate(Object::Dict(record))));
        }
        Ok(self.new_list(result))
    }
}
