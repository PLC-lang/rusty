use insta::assert_snapshot;

use crate::parser::test_utils::parse_buffered;

#[test]
fn declaring_methods_in_functions_is_an_error() {
    let src = r#"
    FUNCTION bar
        METHOD anyMethod
        ;
        END_METHOD
        ;
    END_FUNCTION
    "#;
    let (_, diagnostics) = parse_buffered(src);
    assert_snapshot!(diagnostics, @r"
    error[E001]: Methods cannot be declared in a Function
      ┌─ <internal>:2:14
      │
    2 │     FUNCTION bar
      │              ^^^ Methods cannot be declared in a Function
    ");
}
