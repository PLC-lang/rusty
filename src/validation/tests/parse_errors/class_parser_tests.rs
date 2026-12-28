use crate::validation::test_utils::parse_and_validate_buffered;
use insta::assert_snapshot;

#[test]
fn function_block_can_only_be_extended_once() {
    let src = r#"
        FUNCTION_BLOCK foo
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK bar EXTENDS foo
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK baz EXTENDS foo
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK qux
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK quux EXTENDS bar EXTENDS baz EXTENDS qux
        END_FUNCTION_BLOCK
    "#;

    let diagnostics = parse_and_validate_buffered(src);

    assert_snapshot!(diagnostics, @r"
    error[E114]: Multiple inheritance. POUs can only be extended once.
       ┌─ <internal>:14:49
       │
    14 │         FUNCTION_BLOCK quux EXTENDS bar EXTENDS baz EXTENDS qux
       │                                                 ^^^ Multiple inheritance. POUs can only be extended once.

    error[E114]: Multiple inheritance. POUs can only be extended once.
       ┌─ <internal>:14:61
       │
    14 │         FUNCTION_BLOCK quux EXTENDS bar EXTENDS baz EXTENDS qux
       │                                                             ^^^ Multiple inheritance. POUs can only be extended once.
    ")
}
