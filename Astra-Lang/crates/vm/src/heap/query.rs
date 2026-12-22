//! Query plan encoded as positional operands. Revalidate on entry for decoded images.
use super::{extras::sort_by_value, Dictionary, Heap, Key, Object, Value};
use crate::limits::{Budget, QUERY_CELLS, QUERY_COLUMNS, ROW_LIMIT};
use crate::{native::charge, operations};
use astra_bytecode::Op;
use std::{cmp::Ordering, collections::HashMap};

fn text(v: &Value) -> Result<&str, String> {
    if let Value::Str(s) = v {
        Ok(s)
    } else {
        Err("invalid query operand".into())
    }
}
impl Heap {
    fn field(&self, id: usize, key: &Key) -> Result<&Value, String> {
        self.dict(id)?
            .get(key)
            .ok_or_else(|| format!("missing query field {}", key.value()))
    }
    fn aggregate(&self, kind: &str, key: &Key, ids: &[usize]) -> Result<Value, String> {
        if kind == "count" {
            return Ok(Value::Int(ids.len() as i64));
        }
        if kind.is_empty() {
            return self.field(*ids.first().ok_or("empty group")?, key).cloned();
        }
        let mut acc = if matches!(kind, "sum" | "avg") {
            Some(Value::Int(0))
        } else {
            None
        };
        let mut contributors = 0;
        let mut domain = operations::ComparisonDomain::default();
        for &id in ids {
            let item = self.field(id, key)?;
            if matches!(item, Value::None) {
                continue;
            }
            contributors += 1;
            if kind == "count_nonnull" {
                continue;
            }
            if matches!(kind, "min" | "max") && !domain.accept(item) {
                return Err("incomparable group values".into());
            }
            acc = Some(match (kind, acc) {
                ("sum" | "avg", Some(total)) => operations::binary(Op::Add, total, item.clone())?,
                ("min" | "max", Some(best)) => {
                    let ord =
                        operations::compare(item, &best).ok_or("incomparable group values")?;
                    if ord
                        == if kind == "min" {
                            Ordering::Less
                        } else {
                            Ordering::Greater
                        }
                    {
                        item.clone()
                    } else {
                        best
                    }
                }
                ("min" | "max", None) => item.clone(),
                _ => return Err("invalid aggregate".into()),
            });
        }
        if kind == "count_nonnull" {
            return Ok(Value::Int(contributors));
        }
        if kind == "avg" {
            if contributors == 0 {
                return Ok(Value::None);
            }
            return operations::binary(Op::Div, acc.unwrap(), Value::Int(contributors))
                .map_err(String::from);
        }
        Ok(acc.unwrap_or(Value::None))
    }
    pub(super) fn query(&mut self, args: &[Value], budget: &mut Budget) -> Result<Value, String> {
        let [Value::List(input), filter, cmp, rhs, group, order, direction, columns @ ..] = args
        else {
            return Err("query expects a list of dictionaries".into());
        };
        if columns.is_empty() || columns.len() % 3 != 0 {
            return Err("invalid projection".into());
        }
        let group = text(group)?;
        let order = text(order)?;
        let desc = match text(direction)? {
            "asc" => false,
            "desc" => true,
            _ => return Err("invalid query sort direction".into()),
        };
        let field = |s: &str| Key::Str(s.into());
        let group_key = field(group);
        let order_key = field(order);
        let filter_key = field(text(filter)?);
        let op = match text(cmp)? {
            "" => None,
            "gt" => Some(Op::Gt),
            "ge" => Some(Op::Ge),
            "lt" => Some(Op::Lt),
            "le" => Some(Op::Le),
            "eq" => Some(Op::Eq),
            "ne" => Some(Op::Ne),
            _ => return Err("invalid predicate".into()),
        };
        let mut specs = vec![];
        for triple in columns.chunks_exact(3) {
            let kind = text(&triple[0])?;
            if !matches!(
                kind,
                "" | "sum" | "count" | "count_nonnull" | "avg" | "min" | "max"
            ) {
                return Err("invalid aggregate".into());
            }
            let name = text(&triple[1])?;
            if (kind == "count") != name.is_empty() {
                return Err("invalid aggregate field".into());
            }
            specs.push((kind, field(name), field(text(&triple[2])?)));
        }
        let grouped = !group.is_empty() || specs.iter().any(|(op, _, _)| !op.is_empty());
        if grouped
            && specs
                .iter()
                .any(|(kind, key, _)| kind.is_empty() && (group.is_empty() || *key != group_key))
        {
            return Err("select fields must be grouped or aggregated".into());
        }
        let rows = self.list(*input)?;
        if rows.len() > ROW_LIMIT || specs.len() > QUERY_COLUMNS {
            return Err("query limit exceeded".into());
        }
        charge(budget, rows.len() * (specs.len() + 1))?;
        // A projection without aggregation only needs a flat row index.
        let mut selected = Vec::new();
        let mut groups: Vec<Vec<usize>> = vec![];
        let mut positions = HashMap::new();
        if grouped && group.is_empty() {
            groups.push(vec![])
        }
        for row in rows {
            let Value::Dict(id) = row else {
                return Err("query requires dictionary rows".into());
            };
            if let Some(op) = op {
                let v = self.field(*id, &filter_key)?;
                let matches = if matches!(rhs, Value::None) {
                    match op {
                        Op::Eq => matches!(v, Value::None),
                        Op::Ne => !matches!(v, Value::None),
                        _ => false,
                    }
                } else if matches!(v, Value::None) {
                    false
                } else {
                    operations::binary(op, v.clone(), rhs.clone())? == Value::Bool(true)
                };
                if !matches {
                    continue;
                }
            }
            if !grouped {
                selected.push(*id);
                continue;
            }
            let slot = if group.is_empty() {
                0
            } else {
                let k = Key::new(self.field(*id, &group_key)?.clone())?;
                *positions.entry(k).or_insert_with(|| {
                    groups.push(vec![]);
                    groups.len() - 1
                })
            };
            groups[slot].push(*id);
        }
        drop(positions);
        let count = groups.len() + selected.len();
        if count * specs.len() > QUERY_CELLS {
            return Err("query output limit exceeded".into());
        }
        let mut result = Vec::new();
        let mut ordered = Vec::new();
        if !order.is_empty() {
            ordered.reserve_exact(count);
        } else {
            result.reserve_exact(count);
        }
        for ids in groups
            .iter()
            .map(Vec::as_slice)
            .chain(selected.chunks_exact(1))
        {
            let mut row = Dictionary {
                entries: Vec::with_capacity(specs.len().min(Dictionary::INLINE)),
                ..Default::default()
            };
            for (op, key, alias) in &specs {
                row.set(alias.clone(), self.aggregate(op, key, ids)?);
            }
            if order.is_empty() {
                result.push(Value::Dict(self.allocate(Object::Dict(row))));
                continue;
            }
            let sort = if let Some(v) = row.get(&order_key) {
                v.clone()
            } else if !grouped {
                self.field(ids[0], &order_key)?.clone()
            } else {
                return Err("order by needs a selected alias".into());
            };
            ordered.push((sort, self.allocate(Object::Dict(row))));
        }
        if !order.is_empty() {
            sort_by_value(&mut ordered, |r| &r.0, desc, true, budget)?;
            result.extend(ordered.into_iter().map(|(_, id)| Value::Dict(id)));
        }
        Ok(self.new_list(result))
    }
}
