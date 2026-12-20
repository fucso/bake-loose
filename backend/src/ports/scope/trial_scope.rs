//! Trial 集約の fetch 範囲

/// find が取得する Trial 集約のレイヤー深さ
///
/// 段階的な depth の順序を持つ（`Trial` < `Step` < `Parameter`）。
/// 取得していないレイヤーは空になるが、save は変更履歴だけを反映するので既存データは消えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrialScope {
    /// Trial本体のみ（Step/Parameterは含まない）
    Trial,
    /// Trial + Step（Parameterは含まない）
    Step,
    /// Trial + Step + Parameter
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
