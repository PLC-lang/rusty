use crate::validation::test_utils::parse_and_validate_buffered;

#[test]
fn default_method_impl() {
    let source = r"
        INTERFACE interfaceA
            METHOD methodA : INT
                1 > 2;
                methodA := 5;
            END_METHOD

            PROPERTY_GET propA: INT
                1 > 2;
            END_PROPERTY

            PROPERTY_SET propA: INT
                1 > 2;
            END_PROPERTY
        END_INTERFACE
        ";

    let diagnostics = parse_and_validate_buffered(source);
    insta::assert_snapshot!(diagnostics, @r"
        error[E113]: Interfaces can not have a default implementation
          ┌─ <internal>:4:17
          │
        4 │                 1 > 2;
          │                 ^^^^^ Interfaces can not have a default implementation

        error[E113]: Interfaces can not have a default implementation
          ┌─ <internal>:9:17
          │
        9 │                 1 > 2;
          │                 ^^^^^ Interfaces can not have a default implementation

        error[E113]: Interfaces can not have a default implementation
           ┌─ <internal>:13:17
           │
        13 │                 1 > 2;
           │                 ^^^^^ Interfaces can not have a default implementation
        ");
}

#[test]
fn error_recovery_empty_interface_name() {
    let source = r"
        INTERFACE
            METHOD foo
                VAR_INPUT
                    a : DINT;
                END_VAR
            END_METHOD
        END_INTERFACE
        ";

    let diagnostics = parse_and_validate_buffered(source);
    insta::assert_snapshot!(diagnostics, @r"
        error[E006]: Expected a name for the interface definition but got nothing
          ┌─ <internal>:2:9
          │
        2 │         INTERFACE
          │         ^^^^^^^^^ Expected a name for the interface definition but got nothing
        ");
}

#[test]
fn error_implements_without_declarations() {
    let source = r"
        FUNCTION_BLOCK foo IMPLEMENTS
            METHOD bar
                VAR_INPUT
                    a : DINT;
                END_VAR
            END_METHOD
        END_FUNCTION_BLOCK
        ";

    let diagnostics = parse_and_validate_buffered(source);
    insta::assert_snapshot!(diagnostics, @r"
        error[E006]: Expected a comma separated list of identifiers after `IMPLEMENTS` but got nothing
          ┌─ <internal>:2:28
          │
        2 │         FUNCTION_BLOCK foo IMPLEMENTS
          │                            ^^^^^^^^^^ Expected a comma separated list of identifiers after `IMPLEMENTS` but got nothing
        ");
}
