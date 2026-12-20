//! Bounded joins and stable ordering. Call arguments keep the source rows rooted.
use super::{extras::sort_by_value, Dictionary, Heap, Key, Object, Value};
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
    fn order_fields(&self, value: &Value, budget: &mut Option<u64>) -> Result<Vec<Key>, String> {
        let values = match value {
            Value::List(id) | Value::Tuple(id) => self.list(*id)?,
            Value::Str(_) => std::slice::from_ref(value),
            _ => return Err("order_by expects a field name or a list/tuple of field names".into()),
        };
        if values.is_empty() || values.len() > 8 {
            return Err("order_by requires between 1 and 8 fields".into());
        }
        let mut bytes = 0usize;
        values
            .iter()
            .map(|value| {
                let Value::Str(name) = value else {
                    return Err("order_by field names must be strings".into());
                };
                bytes = bytes
                    .checked_add(name.len())
                    .ok_or("order_by field bytes overflow")?;
                if bytes > KEY_BYTES {
                    return Err("order_by field names exceed 8 MiB".into());
                }
                charge(budget, name.len().saturating_add(1))?;
                Ok(Key::Str(name.clone()))
            })
            .collect()
    }

    fn order_directions(&self, value: Option<&Value>, width: usize) -> Result<Vec<bool>, String> {
        let values = match value {
            None => return Ok(vec![false; width]),
            Some(Value::Bool(direction)) => return Ok(vec![*direction; width]),
            Some(Value::List(id) | Value::Tuple(id)) => self.list(*id)?,
            _ => {
                return Err(
                    "order_by descending must be a boolean or list/tuple of booleans".into(),
                )
            }
        };
        if values.len() != width {
            return Err("order_by needs one direction per field".into());
        }
        values
            .iter()
            .map(|value| match value {
                Value::Bool(direction) => Ok(*direction),
                _ => Err("order_by directions must be booleans".into()),
            })
            .collect()
    }

    fn data_order_by(&mut self, args: &[Value], budget: &mut Option<u64>) -> Result<Value, String> {
        if !(2..=3).contains(&args.len()) {
            return Err("order_by expects rows, fields and optional descending".into());
        }
        let fields = self.order_fields(&args[1], budget)?;
        let width = fields.len();
        let descending = self.order_directions(args.get(2), width)?;
        let (Value::List(input) | Value::Tuple(input)) = &args[0] else {
            return Err("order_by expects a list or tuple of dictionaries".into());
        };
        let input = self.list(*input)?;
        if input.len() > ROW_LIMIT {
            return Err("order_by input exceeds 100000 rows".into());
        }
        charge(budget, input.len())?;
        // Each row retains its original offset into one flat, borrowed key
        // arena. Sorting these pairs avoids both per-row allocations and text
        // copies; no heap mutation or collection occurs until the arena drops.
        let mut rows = Vec::with_capacity(input.len());
        let mut keys = Vec::with_capacity(input.len() * width);
        let mut column_bytes = vec![0usize; width];
        let mut key_bytes = 0usize;
        for row in input {
            let Value::Dict(id) = row else {
                return Err("order_by expects dictionary rows".into());
            };
            let record = self.dict(*id)?;
            rows.push((*id, keys.len()));
            for (column, field) in fields.iter().enumerate() {
                let Key::Str(name) = field else {
                    unreachable!("order_fields only returns string keys");
                };
                charge(budget, name.len().saturating_add(1))?;
                let value = record
                    .get(field)
                    .ok_or_else(|| format!("missing order_by field {name}"))?;
                match value {
                    Value::Str(text) => {
                        key_bytes = key_bytes
                            .checked_add(text.len())
                            .ok_or("order_by key bytes overflow")?;
                        if key_bytes > KEY_BYTES {
                            return Err("order_by keys exceed 8 MiB".into());
                        }
                        charge(budget, text.len())?;
                        column_bytes[column] += text.len();
                    }
                    Value::None | Value::Int(_) | Value::Float(_) | Value::Decimal(_) => {}
                    _ => return Err("order_by keys must be numbers, text or None".into()),
                }
                keys.push(value);
            }
        }
        // Carry a borrowed slice with each sortable row so the shared sorting
        // helper can borrow its key directly from that row, without capturing
        // an unrelated lifetime in the comparator.
        let mut rows: Vec<_> = rows
            .into_iter()
            .map(|(id, offset)| (id, &keys[offset..offset + width]))
            .collect();
        let text_passes = if rows.is_empty() {
            0
        } else {
            rows.len().ilog2() as usize + 1
        };
        for column in (0..width).rev() {
            // Charge approximate comparison byte-work before sorting. The
            // shared helper separately charges the comparison count. The text
            // bound includes validation and long common-prefix comparisons.
            charge(budget, column_bytes[column].saturating_mul(text_passes))?;
            sort_by_value(
                &mut rows,
                |(_, row_keys)| row_keys[column],
                descending[column],
                true,
                budget,
            )?;
        }
        let result = rows.into_iter().map(|(id, _)| Value::Dict(id)).collect();
        drop(keys);
        Ok(self.new_list(result))
    }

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
        if function == NativeFunction::DataOrderBy {
            return self.data_order_by(args, budget);
        }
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
