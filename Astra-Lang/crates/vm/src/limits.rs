//! Limits shared by the interpreter, heap and native services.
pub(crate) const DEFAULT_CALL_LIMIT: usize = 256;
pub(crate) const LOCAL_POOL_LIMIT: usize = 32;
pub(crate) const LOCAL_POOL_MAX_SLOTS: usize = 1024;
pub(crate) const ARRAY_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const CAP: usize = 1024 * 1024;
pub(crate) const FILE_BYTES: usize = 32 * CAP;
pub(crate) const OPEN_RESOURCES: usize = 32;
pub(crate) const ROW_LIMIT: usize = 100_000;
pub(crate) const KEY_BYTES: usize = 8 * CAP;
pub(crate) const KEY_FIELDS: usize = 8;
pub(crate) const QUERY_COLUMNS: usize = 256;
pub(crate) const QUERY_CELLS: usize = 1_000_000;
pub(crate) const SQL_ROWS: usize = 10_000;
pub(crate) const SQL_CELLS: usize = 100_000;
pub(crate) const SQL_BYTES: usize = 8 * CAP;
pub(crate) const SQL_BLOB_BYTES: usize = 100_000;
pub(crate) const SQL_INTERVAL: i32 = 1000;
pub(crate) const SQL_SECONDS: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trap {
    Steps,
    ArrayMemory,
    Permission,
    Payload,
}

/// A native failure can cross string-only library APIs and gain context
/// during rollback. Keep the reason alongside the per-VM work counter.
#[derive(Clone, Copy, Default)]
pub(crate) struct Budget {
    pub(crate) left: Option<u64>,
    pub(crate) trap: Option<Trap>,
}

impl Budget {
    pub(crate) fn new(left: Option<u64>) -> Self {
        Self { left, trap: None }
    }

    #[inline]
    pub(crate) fn tick(&mut self) -> Result<(), &'static str> {
        match self.left {
            Some(0) => {
                self.trap = Some(Trap::Steps);
                Err("VM step limit exceeded")
            }
            Some(n) => {
                self.left = Some(n - 1);
                Ok(())
            }
            None => Ok(()),
        }
    }

    pub(crate) fn fail(&mut self, trap: Trap, message: impl Into<String>) -> String {
        self.trap = Some(trap);
        message.into()
    }
}

pub(crate) fn charge(budget: &mut Budget, work: usize) -> Result<(), String> {
    if let Some(left) = budget.left {
        let work = u64::try_from(work).map_err(|_| "native work count overflow")?;
        let Some(next) = left.checked_sub(work) else {
            return Err(budget.fail(
                Trap::Steps,
                "VM step limit exceeded during native operation",
            ));
        };
        budget.left = Some(next);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytecode_and_native_work_share_a_counter() {
        let mut budget = Budget::new(Some(3));
        budget.tick().unwrap();
        charge(&mut budget, 2).unwrap();
        assert!(budget.tick().is_err());
        assert_eq!(budget.trap, Some(Trap::Steps));
    }

    #[test]
    fn exhausting_exactly_is_distinct_from_overrunning() {
        let mut budget = Budget::new(Some(4));
        charge(&mut budget, 4).unwrap();
        assert_eq!(budget.left, Some(0));
        assert_eq!(budget.trap, None);
        assert!(charge(&mut budget, 1).is_err());
        assert_eq!(budget.trap, Some(Trap::Steps));
        assert!(charge(&mut Budget::default(), usize::MAX).is_ok());
    }
}
