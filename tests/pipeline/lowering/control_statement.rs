use driver::parse_and_annotate;
use insta::assert_snapshot;
use plc_source::SourceCode;

fn serialize(source: impl Into<SourceCode>) -> String {
    let (_, project) = parse_and_annotate("unit-test", vec![source.into()]).unwrap();
    let unit = project.units[0].get_unit();

    unit.implementations
        .iter()
        .find(|implementation| implementation.name == "mainProg")
        .expect("mainProg implementation should exist")
        .statements
        .iter()
        .map(|statement| statement.as_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn elseif_is_lowered_to_else_with_nested_if() {
    let source = r#"
            PROGRAM mainProg
            VAR
                val : INT;
                cVar : CHAR;
            END_VAR

            val := 5;
            cVar := '';

            IF val = 3 THEN
                // Fizz
                cVar := 'f';
            ELSIF val = 5 THEN
                // Buzz
                cVar := 'b';
            ELSE
                cVar := 'x';
            END_IF
            END_PROGRAM
            "#;

    assert_snapshot!(serialize(source), @"
        val := 5
        cVar := ''
        IF val = 3 THEN
            cVar := 'f'
        ELSE
            IF val = 5 THEN
                cVar := 'b'
            ELSE
                cVar := 'x'
            END_IF
        END_IF
        ");
}

#[test]
fn elseif_is_lowered_to_else_with_nested_if_even_if_no_else_is_present() {
    let source = r#"
            PROGRAM mainProg
            VAR
                val : INT;
                cVar : CHAR;
            END_VAR

            val := 5;
            cVar := '';

            IF val = 3 THEN
                // Fizz
                cVar := 'f';
            ELSIF val = 5 THEN
                // Buzz
                cVar := 'b';
            END_IF
            END_PROGRAM
            "#;

    assert_snapshot!(serialize(source), @"
        val := 5
        cVar := ''
        IF val = 3 THEN
            cVar := 'f'
        ELSE
            IF val = 5 THEN
                cVar := 'b'
            END_IF
        END_IF
        ");
}

#[test]
fn elseif_is_lowered_to_else_with_nested_if_when_prenested_in_if() {
    let source = r#"
            PROGRAM mainProg
            VAR
                val : INT;
                cVar : CHAR;
            END_VAR

            val := 5;
            cVar := '';

            IF val = 4 THEN
                cVar := 'a';
            ELSE
                IF val = 3 THEN
                    cVar := 'f';
                ELSIF val = 5 THEN
                    cVar := 'b';
                ELSE
                    cVar := 'x';
                END_IF
            END_IF
            END_PROGRAM
            "#;

    assert_snapshot!(serialize(source), @"
        val := 5
        cVar := ''
        IF val = 4 THEN
            cVar := 'a'
        ELSE
            IF val = 3 THEN
                cVar := 'f'
            ELSE
                IF val = 5 THEN
                    cVar := 'b'
                ELSE
                    cVar := 'x'
                END_IF
            END_IF
        END_IF
        ");
}

#[test]
fn elseif_is_lowered_to_else_with_nested_if_inside_for_loop() {
    let source = r#"
            PROGRAM mainProg
            VAR
                i : INT;
                val : INT;
                cVar : CHAR;
            END_VAR

            val := 5;
            cVar := '';

            FOR i := 0 TO 10 DO
                IF val = 3 THEN
                    cVar := 'f';
                ELSIF val = 5 THEN
                    cVar := 'b';
                ELSE
                    cVar := 'x';
                END_IF
            END_FOR
            END_PROGRAM
            "#;

    assert_snapshot!(serialize(source), @"
        val := 5
        cVar := ''
        alloca __ran_once_0: BOOL
        alloca __is_incrementing_0: BOOL
        alloca __next_0: LINT
        i := 0
        __is_incrementing_0 := TRUE
        WHILE TRUE DO
            __next_0 := i
            IF __ran_once_0 THEN
                __next_0 := __next_0 + 1
                i := __next_0
            END_IF
            __ran_once_0 := TRUE
            IF __is_incrementing_0 THEN
                IF __next_0 > 10 THEN
                    EXIT;
                END_IF
            ELSE
                IF __next_0 < 10 THEN
                    EXIT;
                END_IF
            END_IF
            IF val = 3 THEN
                cVar := 'f'
            ELSE
                IF val = 5 THEN
                    cVar := 'b'
                ELSE
                    cVar := 'x'
                END_IF
            END_IF
        END_WHILE
        ");
}

#[test]
fn elseif_is_lowered_to_else_with_nested_if_inside_while_loop() {
    let source = r#"
            PROGRAM mainProg
            VAR
                i : INT;
                breakOut: INT;
                val : INT;
                cVar : CHAR;
                someCon : BOOL;
            END_VAR

            val := 5;
            cVar := '';
            someCon := TRUE;
            breakOut := 0;

            WHILE someCon DO
                IF val = 3 THEN
                    cVar := 'f';
                    someCon := FALSE;
                ELSIF val = 5 THEN
                    cVar := 'b';
                    someCon := FALSE;
                ELSE
                    cVar := 'x';
                    IF breakOut = 10 THEN
                        someCon := FALSE;
                    END_IF
                    breakOut := breakOut + 1;
                END_IF
            END_WHILE
            END_PROGRAM
            "#;

    assert_snapshot!(serialize(source), @"
        val := 5
        cVar := ''
        someCon := TRUE
        breakOut := 0
        WHILE TRUE DO
            IF NOT someCon THEN
                EXIT;
            END_IF
            IF val = 3 THEN
                cVar := 'f'
                someCon := FALSE
            ELSE
                IF val = 5 THEN
                    cVar := 'b'
                    someCon := FALSE
                ELSE
                    cVar := 'x'
                    IF breakOut = 10 THEN
                        someCon := FALSE
                    END_IF
                    breakOut := breakOut + 1
                END_IF
            END_IF
        END_WHILE
        ");
}
