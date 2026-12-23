//! 未ログインで呼べる操作の許可リスト。
//! ここに無いルートの項目は、未ログインのリクエストでは GraphQL の実行に入る前に拒否する。
//! 許可リストが正しいことは `backend/tests/public_operations.rs` が検査する。

use std::collections::HashSet;

use async_graphql::parser::types::{ExecutableDocument, Selection, SelectionSet};
use async_graphql::Name;

pub const PUBLIC_ROOT_FIELDS: &[&str] = &["sharedTrial", "rateSharedTrial"];

/// 文書に含まれるすべての操作のルートの項目が許可リストにあるか。
/// イントロスペクションの項目（`__schema` など）は、スキーマの構造だけを返すので許可する。
pub fn is_public_document(document: &ExecutableDocument) -> bool {
    document.operations.iter().all(|(_, operation)| {
        selection_set_is_public(
            document,
            &operation.node.selection_set.node,
            &mut HashSet::new(),
        )
    })
}

fn selection_set_is_public<'a>(
    document: &'a ExecutableDocument,
    selection_set: &'a SelectionSet,
    visited_fragments: &mut HashSet<&'a Name>,
) -> bool {
    selection_set
        .items
        .iter()
        .all(|selection| match &selection.node {
            Selection::Field(field) => {
                let name = field.node.name.node.as_str();
                name.starts_with("__") || PUBLIC_ROOT_FIELDS.contains(&name)
            }
            Selection::InlineFragment(fragment) => selection_set_is_public(
                document,
                &fragment.node.selection_set.node,
                visited_fragments,
            ),
            Selection::FragmentSpread(spread) => {
                let name = &spread.node.fragment_name.node;
                if !visited_fragments.insert(name) {
                    return true;
                }
                match document.fragments.get(name) {
                    Some(fragment) => selection_set_is_public(
                        document,
                        &fragment.node.selection_set.node,
                        visited_fragments,
                    ),
                    None => false,
                }
            }
        })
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
