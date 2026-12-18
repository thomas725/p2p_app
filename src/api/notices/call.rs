/// Canonical error text shown when starting a call fails.
#[must_use]
pub fn call_start_failed_notice(err: &str) -> String {
    crate::fmt::call_start_failed_notice(err)
}
