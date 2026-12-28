use test_utils::parse_and_validate_buffered;

#[test]
fn validate_property_call_with_braces() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK fb
        PROPERTY_GET foo: REF_TO DINT END_PROPERTY
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                fb_instance : fb;
            END_VAR

            fb_instance.foo();
        END_FUNCTION
        ",
    );

    insta::assert_snapshot!(diagnostics, @r"
    error[E007]: Properties cannot be called like functions. Remove `()`
       ┌─ <internal>:11:13
       │
    11 │             fb_instance.foo();
       │             ^^^^^^^^^^^^^^^ Properties cannot be called like functions. Remove `()`
    ");
}
