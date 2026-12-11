// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! How many cases a randomised test runs.

/// `full` in CI (GitHub sets `CI`) or with `CONCAT_FULL_TESTS` set, a
/// tenth of it otherwise, so a run on a machine of one's own stays quick.
/// `PROPTEST_CASES`, when set, is the count everywhere. Failures already
/// found replay from the `proptest-regressions` files whatever the count.
pub fn cases(full: u32) -> u32 {
    if let Some(count) = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        return count;
    }
    if std::env::var_os("CI").is_some() || std::env::var_os("CONCAT_FULL_TESTS").is_some() {
        return full;
    }
    (full / 10).clamp(full.min(16), full)
}
