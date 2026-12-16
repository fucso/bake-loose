//! module doc

use std::fmt;

/// A struct
pub struct Foo<'a> {
    name: &'a str, // trailing
}

// line comment
fn url() -> &'static str {
    "http://example.com // not a comment"
}

fn raw() -> &'static str {
    r#"
// inside raw string
/* also inside */
"#
}

fn chars() -> (char, char) {
    ('{', '"')
}

/* block comment
   spanning lines */
/* outer /* nested */ still comment */
#[cfg(test)]
mod tests {
    // test comment
    use super::*;

    #[test]
    fn braces() {
        assert_eq!("}", "}");
    }
}
fn after_tests() {}
