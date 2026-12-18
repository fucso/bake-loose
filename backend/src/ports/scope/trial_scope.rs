//! Trial 集約の fetch 範囲

/// find が取得する Trial 集約のレイヤー深さ（save には指定しない）
///
/// 段階的な depth の順序を持つ（`Trial` < `Step` < `Parameter`）。
/// 取得していないレイヤーは空になる。save は集約が記録した変更だけを反映するため、
/// 部分スコープで取得した集約を save しても、取得していないレイヤーの既存データは消えない。
/// `Default` は実装しない。呼び出し側が必要なレイヤーを必ず明示する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrialScope {
    /// Trial本体のみ（Step/Parameterは含まない）
    Trial,
    /// Trial + Step（Parameterは含まない）
    Step,
    /// Trial + Step + Parameter（全量取得）
    Parameter,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trial_scope_orders_by_depth() {
        assert!(TrialScope::Trial < TrialScope::Step);
        assert!(TrialScope::Step < TrialScope::Parameter);
        assert!(TrialScope::Trial < TrialScope::Parameter);
    }
}
