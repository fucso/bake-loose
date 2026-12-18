//! Trial 集約の fetch / save 範囲

/// find/save が処理対象とする Trial 集約のレイヤー深さ
///
/// 段階的な depth の順序を持つ（`Trial` < `Step` < `Parameter`）。
/// `Default` は実装しない。save に `Parameter` を暗黙に渡すと全 Step/Parameter を
/// 洗い替えるため、find/save とも呼び出し側が scope を必ず明示する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrialScope {
    /// Trial本体のみ（Step/Parameterは含まない）
    Trial,
    /// Trial + Step（Parameterは含まない）
    Step,
    /// Trial + Step + Parameter（従来の全量取得・全量保存と同等）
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
