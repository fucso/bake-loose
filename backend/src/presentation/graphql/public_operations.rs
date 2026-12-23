use std::collections::HashSet;

use async_graphql::parser::types::{ExecutableDocument, Selection, SelectionSet};
use async_graphql::Name;

pub const PUBLIC_ROOT_FIELDS: &[&str] = &["sharedTrial", "rateSharedTrial"];

/// イントロスペクションの項目（`__schema` など）は、スキーマの構造だけを返すので許可する。
/// フラグメントの連鎖が深くてもスタックを使い切らないよう、再帰せず明示的なスタックで辿る。
pub fn is_public_document(document: &ExecutableDocument) -> bool {
    let mut pending: Vec<&SelectionSet> = document
        .operations
        .iter()
        .map(|(_, operation)| &operation.node.selection_set.node)
        .collect();
    let mut visited_fragments: HashSet<&Name> = HashSet::new();

    while let Some(selection_set) = pending.pop() {
        for selection in &selection_set.items {
            match &selection.node {
                Selection::Field(field) => {
                    let name = field.node.name.node.as_str();
                    if !(name.starts_with("__") || PUBLIC_ROOT_FIELDS.contains(&name)) {
                        return false;
                    }
                }
                Selection::InlineFragment(fragment) => {
                    pending.push(&fragment.node.selection_set.node);
                }
                Selection::FragmentSpread(spread) => {
                    let name = &spread.node.fragment_name.node;
                    if !visited_fragments.insert(name) {
                        continue;
                    }
                    match document.fragments.get(name) {
                        Some(fragment) => pending.push(&fragment.node.selection_set.node),
                        None => return false,
                    }
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_graphql::parser::parse_query;

    fn is_public(query: &str) -> bool {
        is_public_document(&parse_query(query).unwrap())
    }

    #[test]
    fn test_allows_only_listed_root_fields() {
        assert!(is_public(r#"{ sharedTrial(id: "x") { id } }"#));
        assert!(is_public(
            r#"mutation { rateSharedTrial(trialId: "x", rating: 1) { id } }"#
        ));
        assert!(is_public("{ __schema { types { name } } __typename }"));
        assert!(!is_public("{ projects { id } }"));
    }

    #[test]
    fn test_deep_fragment_chain_does_not_overflow_the_stack() {
        let depth = 50_000;
        let mut query = String::from("{ ...F0 }");
        for i in 0..depth {
            query.push_str(&format!(" fragment F{i} on Query {{ ...F{} }}", i + 1));
        }
        query.push_str(&format!(
            " fragment F{depth} on Query {{ projects {{ id }} }}"
        ));
        let document = parse_query(&query).unwrap();

        assert!(!is_public_document(&document));
    }

    #[test]
    fn test_rejects_mixed_requests_and_hidden_fields() {
        assert!(!is_public(
            r#"{ sharedTrial(id: "x") { id } projects { id } }"#
        ));
        assert!(!is_public(
            "{ ...F } fragment F on Query { projects { id } }"
        ));
        assert!(!is_public("{ ... on Query { projects { id } } }"));
        assert!(!is_public(
            "query A { __typename } query B { projects { id } }"
        ));
        assert!(!is_public("{ ...Missing }"));
        assert!(is_public(
            "{ ...F } fragment F on Query { ...F __typename }"
        ));
    }
}
