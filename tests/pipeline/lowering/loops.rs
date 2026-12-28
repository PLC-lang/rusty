use driver::parse_and_annotate;
use plc_source::SourceCode;

fn serialize(source: impl Into<SourceCode>) -> String {
    let (_, project) = parse_and_annotate("unit-test", vec![source.into()]).unwrap();
    let unit = project.units[0].get_unit();

    let mut result = Vec::new();
    let statements = &unit.implementations.iter().find(|it| &it.name == "main").unwrap().statements;

    for statement in statements {
        result.push(statement.as_string());
    }

    result.join("\n")
}

mod while_loops {
    #[test]
    fn empty() {
        let source = r#"
                FUNCTION main
                    VAR
                        a, b, c : INT;
                    END_VAR

                    WHILE 1 > 2 DO
                        a := b;
                        b := c;
                        c := a;
                    END_WHILE
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            WHILE TRUE DO
                IF NOT 1 > 2 THEN
                    EXIT;
                END_IF
                a := b
                b := c
                c := a
            END_WHILE
            ");
    }

    #[test]
    fn while_true_exit() {
        let source = r#"
                FUNCTION main
                    WHILE TRUE DO
                        EXIT;
                    END_WHILE
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @r"
            WHILE TRUE DO
                IF NOT TRUE THEN
                    EXIT;
                END_IF
                EXIT;
                
            END_WHILE
            ");
    }

    #[test]
    fn and_condition() {
        let source = r#"
                FUNCTION main
                    VAR
                        a, b, c : INT;
                    END_VAR

                    WHILE 1 > 2 AND 2 < 3 DO
                        a := b;
                        b := c;
                        c := a;
                    END_WHILE
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            WHILE TRUE DO
                IF NOT 1 > 2 AND 2 < 3 THEN
                    EXIT;
                END_IF
                a := b
                b := c
                c := a
            END_WHILE
            ");
    }

    #[test]
    fn and_or_condition() {
        let source = r#"
                FUNCTION main
                    VAR
                        a, b, c : INT;
                    END_VAR

                    WHILE (1 > 2 AND 2 < 3) OR 3 = 4 DO
                        a := b;
                        b := c;
                        c := a;
                    END_WHILE
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            WHILE TRUE DO
                IF NOT (1 > 2 AND 2 < 3) OR 3 = 4 THEN
                    EXIT;
                END_IF
                a := b
                b := c
                c := a
            END_WHILE
            ");
    }

    #[test]
    fn nested() {
        let source = r#"
                FUNCTION main
                    VAR
                        a, b, c : INT;
                    END_VAR

                    WHILE 1 > 2 DO
                        a := b;

                        WHILE 3 < 4 DO
                            c := a;
                        END_WHILE

                        b := c;
                    END_WHILE
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            WHILE TRUE DO
                IF NOT 1 > 2 THEN
                    EXIT;
                END_IF
                a := b
                WHILE TRUE DO
                    IF NOT 3 < 4 THEN
                        EXIT;
                    END_IF
                    c := a
                END_WHILE
                b := c
            END_WHILE
            ");
    }
}

mod repeat_loops {
    #[test]
    fn empty() {
        let source = r#"
                FUNCTION main
                    VAR
                        a, b, c : INT;
                    END_VAR

                    REPEAT
                        a := b;
                        b := c;
                        c := a;
                    UNTIL 1 > 2
                    END_REPEAT
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @r"
            alloca __ran_once_0: BOOL
            WHILE TRUE DO
                IF __ran_once_0 THEN
                    IF 1 > 2 THEN
                        EXIT;
                    END_IF
                END_IF
                __ran_once_0 := TRUE
                a := b
                b := c
                c := a
            END_WHILE
            ");
    }

    #[test]
    fn condition_is_checked_on_second_iteration() {
        let source = r#"
                FUNCTION main
                    VAR
                        x : BOOL;
                    END_VAR

                    REPEAT
                        x;
                    UNTIL x
                    END_REPEAT
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @r"
            alloca __ran_once_0: BOOL
            WHILE TRUE DO
                IF __ran_once_0 THEN
                    IF x THEN
                        EXIT;
                    END_IF
                END_IF
                __ran_once_0 := TRUE
                x
            END_WHILE
            ");
    }

    #[test]
    fn and_condition() {
        let source = r#"
                FUNCTION main
                    VAR
                        a, b, c : INT;
                    END_VAR

                    REPEAT
                        a := b;
                        b := c;
                        c := a;
                    UNTIL 1 > 2 AND 2 < 3
                    END_REPEAT
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @r"
            alloca __ran_once_0: BOOL
            WHILE TRUE DO
                IF __ran_once_0 THEN
                    IF 1 > 2 AND 2 < 3 THEN
                        EXIT;
                    END_IF
                END_IF
                __ran_once_0 := TRUE
                a := b
                b := c
                c := a
            END_WHILE
            ");
    }

    #[test]
    fn and_or_condition() {
        let source = r#"
                FUNCTION main
                    VAR
                        a, b, c : INT;
                    END_VAR

                    REPEAT
                        a := b;
                        b := c;
                        c := a;
                    UNTIL (1 > 2 AND 2 < 3) OR 3 = 4
                    END_REPEAT
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @r"
            alloca __ran_once_0: BOOL
            WHILE TRUE DO
                IF __ran_once_0 THEN
                    IF (1 > 2 AND 2 < 3) OR 3 = 4 THEN
                        EXIT;
                    END_IF
                END_IF
                __ran_once_0 := TRUE
                a := b
                b := c
                c := a
            END_WHILE
            ");
    }

    #[test]
    fn nested() {
        let source = r#"
                FUNCTION main
                    VAR
                        a, b, c : INT;
                    END_VAR

                    REPEAT
                        a := b;
                        REPEAT
                            b := c;
                        UNTIL 3 < 4
                        END_REPEAT
                        c := a;
                    UNTIL 1 > 2
                    END_REPEAT
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @r"
            alloca __ran_once_1: BOOL
            WHILE TRUE DO
                IF __ran_once_1 THEN
                    IF 1 > 2 THEN
                        EXIT;
                    END_IF
                END_IF
                __ran_once_1 := TRUE
                a := b
                alloca __ran_once_0: BOOL
                WHILE TRUE DO
                    IF __ran_once_0 THEN
                        IF 3 < 4 THEN
                            EXIT;
                        END_IF
                    END_IF
                    __ran_once_0 := TRUE
                    b := c
                END_WHILE
                c := a
            END_WHILE
            ");
    }
}

mod for_loops {
    #[test]
    fn default_step() {
        let source = r#"
                FUNCTION main
                    VAR
                        i : INT;
                        a, b : INT;
                    END_VAR

                    FOR i := 0 TO 10 DO
                        a := b;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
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
                a := b
            END_WHILE
            ");
    }

    #[test]
    fn explicit_step_and_continue() {
        let source = r#"
                FUNCTION main
                    VAR
                        i, step, max, a, b : INT;
                    END_VAR

                    FOR i := a TO max BY step DO
                        b := a;
                        CONTINUE;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := a
            __is_incrementing_0 := step > 0
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + step
                    i := __next_0
                END_IF
                __ran_once_0 := TRUE
                IF __is_incrementing_0 THEN
                    IF __next_0 > max THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < max THEN
                        EXIT;
                    END_IF
                END_IF
                b := a
                CONTINUE;
                
            END_WHILE
            ");
    }

    #[test]
    fn zero_step() {
        let source = r#"
                FUNCTION main
                    VAR
                        i : INT;
                    END_VAR

                    FOR i := 1 TO 3 BY 0 DO
                        CONTINUE;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := 1
            __is_incrementing_0 := 0 > 0
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + 0
                    i := __next_0
                END_IF
                __ran_once_0 := TRUE
                IF __is_incrementing_0 THEN
                    IF __next_0 > 3 THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < 3 THEN
                        EXIT;
                    END_IF
                END_IF
                CONTINUE;
                
            END_WHILE
            ");
    }

    #[test]
    fn explicit_positive_step_no_iteration_when_start_exceeds_end() {
        let source = r#"
                FUNCTION main
                    VAR
                        i : INT;
                    END_VAR

                    FOR i := 5 TO 1 BY 2 DO
                        EXIT;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := 5
            __is_incrementing_0 := 2 > 0
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + 2
                    i := __next_0
                END_IF
                __ran_once_0 := TRUE
                IF __is_incrementing_0 THEN
                    IF __next_0 > 1 THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < 1 THEN
                        EXIT;
                    END_IF
                END_IF
                EXIT;
                
            END_WHILE
            ");
    }

    #[test]
    fn explicit_negative_step_no_iteration_when_start_is_below_end() {
        let source = r#"
                FUNCTION main
                    VAR
                        i : INT;
                    END_VAR

                    FOR i := 1 TO 5 BY -1 DO
                        EXIT;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := 1
            __is_incrementing_0 := -1 > 0
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + -1
                    i := __next_0
                END_IF
                __ran_once_0 := TRUE
                IF __is_incrementing_0 THEN
                    IF __next_0 > 5 THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < 5 THEN
                        EXIT;
                    END_IF
                END_IF
                EXIT;
                
            END_WHILE
            ");
    }

    #[test]
    fn equal_bounds() {
        let source = r#"
                FUNCTION main
                    VAR
                        i, a : INT;
                    END_VAR

                    FOR i := 4 TO 4 DO
                        a := i;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := 4
            __is_incrementing_0 := TRUE
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + 1
                    i := __next_0
                END_IF
                __ran_once_0 := TRUE
                IF __is_incrementing_0 THEN
                    IF __next_0 > 4 THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < 4 THEN
                        EXIT;
                    END_IF
                END_IF
                a := i
            END_WHILE
            ");
    }

    #[test]
    fn mutable_end_expression() {
        let source = r#"
                FUNCTION main
                    VAR
                        i, max : INT;
                    END_VAR

                    FOR i := 0 TO max DO
                        max := max - 1;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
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
                    IF __next_0 > max THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < max THEN
                        EXIT;
                    END_IF
                END_IF
                max := max - 1
            END_WHILE
            ");
    }

    #[test]
    fn mutable_step_expression() {
        let source = r#"
                FUNCTION main
                    VAR
                        i, step : INT;
                    END_VAR

                    FOR i := 0 TO 10 BY step DO
                        step := step + 1;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := 0
            __is_incrementing_0 := step > 0
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + step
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
                step := step + 1
            END_WHILE
            ");
    }

    #[test]
    fn continue_in_nested_if() {
        let source = r#"
                FUNCTION main
                    VAR
                        i, a, b, c, d : INT;
                    END_VAR

                    FOR i := a TO b DO
                        IF c > d THEN
                            CONTINUE;
                        END_IF
                        c := i;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := a
            __is_incrementing_0 := TRUE
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + 1
                    i := __next_0
                END_IF
                __ran_once_0 := TRUE
                IF __is_incrementing_0 THEN
                    IF __next_0 > b THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < b THEN
                        EXIT;
                    END_IF
                END_IF
                IF c > d THEN
                    CONTINUE;
                    
                END_IF
                c := i
            END_WHILE
            ");
    }

    #[test]
    fn exit_in_body() {
        let source = r#"
                FUNCTION main
                    VAR
                        i, a, b : INT;
                    END_VAR

                    FOR i := a TO b DO
                        EXIT;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := a
            __is_incrementing_0 := TRUE
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + 1
                    i := __next_0
                END_IF
                __ran_once_0 := TRUE
                IF __is_incrementing_0 THEN
                    IF __next_0 > b THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < b THEN
                        EXIT;
                    END_IF
                END_IF
                EXIT;
                
            END_WHILE
            ");
    }

    #[test]
    fn nested_with_explicit_steps() {
        let source = r#"
                FUNCTION main
                    VAR
                        i, j, start, finish, outer_step, inner_step, a : INT;
                    END_VAR

                    FOR i := start TO finish BY outer_step DO
                        FOR j := 10 TO 0 BY inner_step DO
                            a := j;
                        END_FOR
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_1: BOOL
            alloca __is_incrementing_1: BOOL
            alloca __next_1: LINT
            i := start
            __is_incrementing_1 := outer_step > 0
            WHILE TRUE DO
                __next_1 := i
                IF __ran_once_1 THEN
                    __next_1 := __next_1 + outer_step
                    i := __next_1
                END_IF
                __ran_once_1 := TRUE
                IF __is_incrementing_1 THEN
                    IF __next_1 > finish THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_1 < finish THEN
                        EXIT;
                    END_IF
                END_IF
                alloca __ran_once_0: BOOL
                alloca __is_incrementing_0: BOOL
                alloca __next_0: LINT
                j := 10
                __is_incrementing_0 := inner_step > 0
                WHILE TRUE DO
                    __next_0 := j
                    IF __ran_once_0 THEN
                        __next_0 := __next_0 + inner_step
                        j := __next_0
                    END_IF
                    __ran_once_0 := TRUE
                    IF __is_incrementing_0 THEN
                        IF __next_0 > 0 THEN
                            EXIT;
                        END_IF
                    ELSE
                        IF __next_0 < 0 THEN
                            EXIT;
                        END_IF
                    END_IF
                    a := j
                END_WHILE
            END_WHILE
            ");
    }

    #[test]
    fn nested() {
        let source = r#"
                FUNCTION main
                    VAR
                        i, j, a, b, c : INT;
                    END_VAR

                    FOR i := a TO b BY c DO
                        FOR j := 0 TO 2 DO
                            a := j;
                        END_FOR
                        b := i;
                    END_FOR
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::serialize(source), @"
            alloca __ran_once_1: BOOL
            alloca __is_incrementing_1: BOOL
            alloca __next_1: LINT
            i := a
            __is_incrementing_1 := c > 0
            WHILE TRUE DO
                __next_1 := i
                IF __ran_once_1 THEN
                    __next_1 := __next_1 + c
                    i := __next_1
                END_IF
                __ran_once_1 := TRUE
                IF __is_incrementing_1 THEN
                    IF __next_1 > b THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_1 < b THEN
                        EXIT;
                    END_IF
                END_IF
                alloca __ran_once_0: BOOL
                alloca __is_incrementing_0: BOOL
                alloca __next_0: LINT
                j := 0
                __is_incrementing_0 := TRUE
                WHILE TRUE DO
                    __next_0 := j
                    IF __ran_once_0 THEN
                        __next_0 := __next_0 + 1
                        j := __next_0
                    END_IF
                    __ran_once_0 := TRUE
                    IF __is_incrementing_0 THEN
                        IF __next_0 > 2 THEN
                            EXIT;
                        END_IF
                    ELSE
                        IF __next_0 < 2 THEN
                            EXIT;
                        END_IF
                    END_IF
                    a := j
                END_WHILE
                b := i
            END_WHILE
            ");
    }
}
