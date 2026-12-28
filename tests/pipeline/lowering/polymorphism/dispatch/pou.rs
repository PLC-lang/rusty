use driver::parse_and_annotate;
use plc_source::SourceCode;

fn lower_statements(source: impl Into<SourceCode>, pous: &[&str]) -> Vec<String> {
    let (_, project) = parse_and_annotate("unit-test", vec![source.into()]).unwrap();
    let unit = project.units[0].get_unit();

    let mut result = Vec::new();
    for pou in pous {
        result.push(format!("// Statements in {pou}"));
        let statements = &unit.implementations.iter().find(|it| &it.name == pou).unwrap().statements;
        let statements_str = statements.iter().map(|statement| statement.as_string()).collect::<Vec<_>>();

        result.extend(statements_str);
    }

    result
}

#[test]
fn this_body_calls_are_untouched_and_this_method_calls_are_lowered() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD foo
                    THIS^();
                    THIS^.bar();
                END_METHOD

                METHOD bar
                END_METHOD

                THIS^();
                THIS^.bar();
            END_FUNCTION_BLOCK
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["A", "A.foo"]), @r#"
        [
            "// Statements in A",
            "THIS^()",
            "__vtable_A#(THIS^.__vtable^).bar^(A#(THIS^))",
            "// Statements in A.foo",
            "THIS^()",
            "__vtable_A#(THIS^.__vtable^).bar^(A#(THIS^))",
        ]
        "#);
}

#[test]
fn super_calls_are_untouched() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD foo
                END_METHOD
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B EXTENDS A
                METHOD foo
                    SUPER^();
                    SUPER^.foo();
                END_METHOD

                SUPER^();
                SUPER^.foo();
            END_FUNCTION_BLOCK
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["B", "B.foo"]), @r#"
        [
            "// Statements in B",
            "__A()",
            "__A.foo()",
            "// Statements in B.foo",
            "__A()",
            "__A.foo()",
        ]
        "#);
}

#[test]
fn function_calls_are_untouched() {
    let source = r#"
            FUNCTION foo
            END_FUNCTION

            FUNCTION main
                foo();
            END_FUNCTION
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["main"]), @r#"
        [
            "// Statements in main",
            "foo()",
        ]
        "#);
}

#[test]
fn method_calls_with_instance_base_are_untouched() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD alpha
                END_METHOD
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B
                VAR
                    instanceA: A;
                END_VAR

                METHOD bravo
                    instanceA();
                    instanceA.alpha();
                END_METHOD

                instanceA();
                instanceA.alpha();
            END_FUNCTION_BLOCK
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["B", "B.bravo"]), @r#"
        [
            "// Statements in B",
            "instanceA()",
            "instanceA.alpha()",
            "// Statements in B.bravo",
            "instanceA()",
            "instanceA.alpha()",
        ]
        "#);
}

#[test]
fn method_calls_in_program_methods_are_untouched() {
    let source = r#"
            PROGRAM mainProg
                METHOD alpha
                    VAR_INPUT
                        in1, in2: DINT;
                    END_VAR
                END_METHOD

                METHOD bravo
                    alpha(1, 2);
                    alpha(in1 := 1, in2 := 2);
                END_METHOD
            END_PROGRAM
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["mainProg.bravo"]), @r#"
        [
            "// Statements in mainProg.bravo",
            "alpha(1, 2)",
            "alpha(in1 := 1, in2 := 2)",
        ]
        "#);
}

#[test]
fn only_function_block_calls_through_program_reference_are_lowered() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD bravo
                END_METHOD
            END_FUNCTION_BLOCK

            PROGRAM mainProg
                VAR_INPUT
                    in: DINT;
                END_VAR

                VAR
                    refA: REFERENCE TO A;
                END_VAR

                METHOD alpha
                END_METHOD
            END_PROGRAM

            FUNCTION main
                VAR
                    refProg: REFERENCE TO mainProg;
                END_VAR

                refProg();
                refProg(in := 1);
                refProg.alpha();
                refProg.refA.bravo();
            END_FUNCTION
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["main"]), @r#"
        [
            "// Statements in main",
            "__main_refProg__ctor(refProg)",
            "refProg()",
            "refProg(in := 1)",
            "refProg.alpha()",
            "__vtable_A#(refProg.refA.__vtable^).bravo^(A#(refProg.refA))",
        ]
        "#);
}

#[test]
fn method_arguments_are_untouched() {
    let source = r#"
            FUNCTION_BLOCK A
                VAR
                    localIn, localOut, localInout: DINT;
                END_VAR

                METHOD alpha
                END_METHOD

                METHOD bravo
                    VAR_INPUT
                        in: DINT;
                    END_VAR
                END_METHOD

                METHOD charlie
                    VAR_INPUT
                        in: DINT;
                    END_VAR

                    VAR_OUTPUT
                        out: DINT;
                    END_VAR
                END_METHOD

                METHOD delta
                    VAR_INPUT
                        in: DINT;
                    END_VAR

                    VAR_OUTPUT
                        out: DINT;
                    END_VAR

                    VAR_IN_OUT
                        inout: DINT;
                    END_VAR
                END_METHOD

                alpha();

                bravo(1);
                bravo(localIn);

                bravo(in := 1);
                bravo(in := localIn);

                charlie(1, localOut);
                charlie(localIn, localOut);

                charlie(in := 1, out => localOut);
                charlie(in := localIn, out => localOut);

                delta(1, localOut, localInout);
                delta(localIn, localOut, localInout);

                delta(in := 1, out => localOut, inout := localInout);
                delta(inout := localInout, in := localIn, out => localOut);
            END_FUNCTION_BLOCK
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["A"]), @r#"
        [
            "// Statements in A",
            "__vtable_A#(THIS^.__vtable^).alpha^(A#(THIS^))",
            "__vtable_A#(THIS^.__vtable^).bravo^(A#(THIS^), 1)",
            "__vtable_A#(THIS^.__vtable^).bravo^(A#(THIS^), localIn)",
            "__vtable_A#(THIS^.__vtable^).bravo^(A#(THIS^), in := 1)",
            "__vtable_A#(THIS^.__vtable^).bravo^(A#(THIS^), in := localIn)",
            "__vtable_A#(THIS^.__vtable^).charlie^(A#(THIS^), 1, localOut)",
            "__vtable_A#(THIS^.__vtable^).charlie^(A#(THIS^), localIn, localOut)",
            "__vtable_A#(THIS^.__vtable^).charlie^(A#(THIS^), in := 1, out => localOut)",
            "__vtable_A#(THIS^.__vtable^).charlie^(A#(THIS^), in := localIn, out => localOut)",
            "__vtable_A#(THIS^.__vtable^).delta^(A#(THIS^), 1, localOut, localInout)",
            "__vtable_A#(THIS^.__vtable^).delta^(A#(THIS^), localIn, localOut, localInout)",
            "__vtable_A#(THIS^.__vtable^).delta^(A#(THIS^), in := 1, out => localOut, inout := localInout)",
            "__vtable_A#(THIS^.__vtable^).delta^(A#(THIS^), inout := localInout, in := localIn, out => localOut)",
        ]
        "#);
}

#[test]
fn polymorphic_calls_in_methods() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD alpha
                    bravo();
                END_METHOD

                METHOD bravo
                    alpha();
                END_METHOD

                alpha();
                bravo();
            END_FUNCTION_BLOCK
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["A", "A.alpha", "A.bravo"]), @r#"
        [
            "// Statements in A",
            "__vtable_A#(THIS^.__vtable^).alpha^(A#(THIS^))",
            "__vtable_A#(THIS^.__vtable^).bravo^(A#(THIS^))",
            "// Statements in A.alpha",
            "__vtable_A#(THIS^.__vtable^).bravo^(A#(THIS^))",
            "// Statements in A.bravo",
            "__vtable_A#(THIS^.__vtable^).alpha^(A#(THIS^))",
        ]
        "#);
}

#[test]
fn polymorphic_calls_in_methods_with_inheritance() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD alpha
                END_METHOD

                alpha();
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B EXTENDS A
                METHOD bravo
                    alpha();
                END_METHOD

                alpha();
                bravo();
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK C EXTENDS B
                METHOD bravo
                    // Overridden
                    alpha();
                    charlie();
                END_METHOD

                METHOD charlie
                    alpha();
                    bravo();
                END_METHOD

                alpha();
                bravo();
                charlie();
            END_FUNCTION_BLOCK
        "#;

    insta::assert_debug_snapshot!(
        lower_statements(source, &["A", "A.alpha", "B", "B.bravo", "C", "C.bravo", "C.charlie"]),
        @r#"
        [
            "// Statements in A",
            "__vtable_A#(THIS^.__vtable^).alpha^(A#(THIS^))",
            "// Statements in A.alpha",
            "// Statements in B",
            "__vtable_B#(THIS^.__A.__vtable^).alpha^(A#(THIS^))",
            "__vtable_B#(THIS^.__A.__vtable^).bravo^(B#(THIS^))",
            "// Statements in B.bravo",
            "__vtable_B#(THIS^.__A.__vtable^).alpha^(A#(THIS^))",
            "// Statements in C",
            "__vtable_C#(THIS^.__B.__A.__vtable^).alpha^(A#(THIS^))",
            "__vtable_C#(THIS^.__B.__A.__vtable^).bravo^(C#(THIS^))",
            "__vtable_C#(THIS^.__B.__A.__vtable^).charlie^(C#(THIS^))",
            "// Statements in C.bravo",
            "__vtable_C#(THIS^.__B.__A.__vtable^).alpha^(A#(THIS^))",
            "__vtable_C#(THIS^.__B.__A.__vtable^).charlie^(C#(THIS^))",
            "// Statements in C.charlie",
            "__vtable_C#(THIS^.__B.__A.__vtable^).alpha^(A#(THIS^))",
            "__vtable_C#(THIS^.__B.__A.__vtable^).bravo^(C#(THIS^))",
        ]
        "#
    );
}

#[test]
fn polymorphic_call_as_argument() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD alpha: DINT
                    alpha := 5;
                END_METHOD

                METHOD bravo
                    VAR_INPUT
                        in: DINT;
                    END_VAR
                END_METHOD

                bravo(alpha());
            END_FUNCTION_BLOCK
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["A"]), @r#"
        [
            "// Statements in A",
            "__vtable_A#(THIS^.__vtable^).bravo^(A#(THIS^), __vtable_A#(THIS^.__vtable^).alpha^(A#(THIS^)))",
        ]
        "#);
}

#[test]
fn polymorphic_calls_through_pointer_variables() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD alpha
                END_METHOD
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B EXTENDS A
                METHOD bravo
                END_METHOD
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK C EXTENDS B
                METHOD charlie
                END_METHOD
            END_FUNCTION_BLOCK

            FUNCTION operateOnA
                VAR_IN_OUT
                    refInstanceA: POINTER TO A;
                END_VAR

                refInstanceA^.alpha();
            END_FUNCTION

            FUNCTION main
                VAR
                    refInstanceA: POINTER TO A;
                    refInstanceB: POINTER TO B;
                    refInstanceC: POINTER TO C;

                    refInstanceArrayA: ARRAY[1..5] OF POINTER TO A;
                    refInstanceArrayB: ARRAY[1..5] OF POINTER TO B;
                    refInstanceArrayC: ARRAY[1..5] OF POINTER TO C;
                END_VAR

                refInstanceA^.alpha();
                refInstanceB^.bravo();
                refInstanceC^.charlie();

                refInstanceArrayA[1]^.alpha();
                refInstanceArrayB[1]^.bravo();
                refInstanceArrayC[1]^.charlie();
            END_FUNCTION
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["main", "operateOnA"]), @r#"
        [
            "// Statements in main",
            "__main_refInstanceA__ctor(refInstanceA)",
            "__main_refInstanceB__ctor(refInstanceB)",
            "__main_refInstanceC__ctor(refInstanceC)",
            "__main_refInstanceArrayA__ctor(refInstanceArrayA)",
            "__main_refInstanceArrayB__ctor(refInstanceArrayB)",
            "__main_refInstanceArrayC__ctor(refInstanceArrayC)",
            "__vtable_A#(refInstanceA^.__vtable^).alpha^(A#(refInstanceA^))",
            "__vtable_B#(refInstanceB^.__A.__vtable^).bravo^(B#(refInstanceB^))",
            "__vtable_C#(refInstanceC^.__B.__A.__vtable^).charlie^(C#(refInstanceC^))",
            "__vtable_A#(refInstanceArrayA[1]^.__vtable^).alpha^(A#(refInstanceArrayA[1]^))",
            "__vtable_B#(refInstanceArrayB[1]^.__A.__vtable^).bravo^(B#(refInstanceArrayB[1]^))",
            "__vtable_C#(refInstanceArrayC[1]^.__B.__A.__vtable^).charlie^(C#(refInstanceArrayC[1]^))",
            "// Statements in operateOnA",
            "__vtable_A#(refInstanceA^.__vtable^).alpha^(A#(refInstanceA^))",
        ]
        "#);
}

#[test]
fn polymorphic_function_block_calls() {
    let source = r#"
            FUNCTION_BLOCK A
                VAR_INPUT
                    in: DINT;
                END_VAR

                VAR_OUTPUT
                    out: DINT;
                END_VAR

                VAR_IN_OUT
                    inout: DINT;
                END_VAR
            END_FUNCTION_BLOCK

            FUNCTION main
                VAR
                    refInstanceA: POINTER TO A;
                    localIn, localOut, localInout: DINT;
                END_VAR

                refInstanceA^();
                refInstanceA^(1, 2, 3); // Not valid per-se
                refInstanceA^(localIn, localOut, localInout);
                refInstanceA^(in := localIn, out => localOut, inout := localInOut);
            END_FUNCTION
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["main"]), @r#"
        [
            "// Statements in main",
            "__main_refInstanceA__ctor(refInstanceA)",
            "__vtable_A#(refInstanceA^.__vtable^).__body^(refInstanceA^)",
            "__vtable_A#(refInstanceA^.__vtable^).__body^(refInstanceA^, 1, 2, 3)",
            "__vtable_A#(refInstanceA^.__vtable^).__body^(refInstanceA^, localIn, localOut, localInout)",
            "__vtable_A#(refInstanceA^.__vtable^).__body^(refInstanceA^, in := localIn, out => localOut, inout := localInOut)",
        ]
        "#);
}

#[test]
fn polymorphic_function_block_call_through_member_variable() {
    let source = r#"
            FUNCTION_BLOCK A
                VAR
                    refB: POINTER TO B;
                END_VAR
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B
                VAR
                    refC: POINTER TO C;
                END_VAR
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK C
            END_FUNCTION_BLOCK

            FUNCTION main
                VAR
                    refInstanceA: POINTER TO A;
                END_VAR

                refInstanceA^();
                refInstanceA^.refB^();
                refInstanceA^.refB^.refC^();
            END_FUNCTION
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["main"]), @r#"
        [
            "// Statements in main",
            "__main_refInstanceA__ctor(refInstanceA)",
            "__vtable_A#(refInstanceA^.__vtable^).__body^(refInstanceA^)",
            "__vtable_B#(refInstanceA^.refB^.__vtable^).__body^(refInstanceA^.refB^)",
            "__vtable_C#(refInstanceA^.refB^.refC^.__vtable^).__body^(refInstanceA^.refB^.refC^)",
        ]
        "#);
}

#[test]
fn ref_to() {
    let source = r#"
            FUNCTION_BLOCK A
                VAR
                    refB: REF_TO B;
                END_VAR
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B
                VAR
                    refC: REF_TO C;
                END_VAR
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK C
            END_FUNCTION_BLOCK

            FUNCTION main
                VAR
                    refInstanceA: REF_TO A;
                END_VAR

                refInstanceA^();
                refInstanceA^.refB^();
                refInstanceA^.refB^.refC^();
            END_FUNCTION
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["main"]), @r#"
        [
            "// Statements in main",
            "__main_refInstanceA__ctor(refInstanceA)",
            "__vtable_A#(refInstanceA^.__vtable^).__body^(refInstanceA^)",
            "__vtable_B#(refInstanceA^.refB^.__vtable^).__body^(refInstanceA^.refB^)",
            "__vtable_C#(refInstanceA^.refB^.refC^.__vtable^).__body^(refInstanceA^.refB^.refC^)",
        ]
        "#);
}

#[test]
fn reference_to() {
    let source = r#"
            FUNCTION_BLOCK A
                VAR
                    refB: REFERENCE TO B;
                END_VAR
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B
                VAR
                    refC: REFERENCE TO C;
                END_VAR
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK C
            END_FUNCTION_BLOCK

            FUNCTION main
                VAR
                    refInstanceA: REFERENCE TO A;
                END_VAR

                refInstanceA();
                refInstanceA.refB();
                refInstanceA.refB.refC();
            END_FUNCTION
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["main"]), @r#"
        [
            "// Statements in main",
            "__main_refInstanceA__ctor(refInstanceA)",
            "__vtable_A#(refInstanceA.__vtable^).__body^(refInstanceA)",
            "__vtable_B#(refInstanceA.refB.__vtable^).__body^(refInstanceA.refB)",
            "__vtable_C#(refInstanceA.refB.refC.__vtable^).__body^(refInstanceA.refB.refC)",
        ]
        "#);
}

#[test]
fn polymorphic_calls_through_pointers_in_function_blocks_use_the_pointer_target_vtable() {
    let source = r#"
            FUNCTION_BLOCK A
                METHOD alpha
                END_METHOD
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B
                VAR
                    refToA: REF_TO A;
                    pointerToA: POINTER TO A;
                    referenceToA: REFERENCE TO A;
                END_VAR

                METHOD bravo
                    refToA^.alpha();
                    pointerToA^.alpha();
                    referenceToA.alpha();
                    referenceToA();
                    bravo();
                END_METHOD

                refToA^.alpha();
                pointerToA^.alpha();
                referenceToA.alpha();
                refToA^();
                bravo();
            END_FUNCTION_BLOCK
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["B", "B.bravo"]), @r#"
        [
            "// Statements in B",
            "__vtable_A#(refToA^.__vtable^).alpha^(A#(refToA^))",
            "__vtable_A#(pointerToA^.__vtable^).alpha^(A#(pointerToA^))",
            "__vtable_A#(referenceToA.__vtable^).alpha^(A#(referenceToA))",
            "__vtable_A#(refToA^.__vtable^).__body^(refToA^)",
            "__vtable_B#(THIS^.__vtable^).bravo^(B#(THIS^))",
            "// Statements in B.bravo",
            "__vtable_A#(refToA^.__vtable^).alpha^(A#(refToA^))",
            "__vtable_A#(pointerToA^.__vtable^).alpha^(A#(pointerToA^))",
            "__vtable_A#(referenceToA.__vtable^).alpha^(A#(referenceToA))",
            "__vtable_A#(referenceToA.__vtable^).__body^(referenceToA)",
            "__vtable_B#(THIS^.__vtable^).bravo^(B#(THIS^))",
        ]
        "#);
}

#[test]
fn polymorphic_calls_through_pointers_in_class_methods_use_the_pointer_target_vtable() {
    let source = r#"
            CLASS A
                METHOD alpha
                END_METHOD
            END_CLASS

            CLASS B
                VAR
                    refToA: REF_TO A;
                END_VAR

                METHOD bravo
                    refToA^.alpha();
                END_METHOD
            END_CLASS
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["B.bravo"]), @r#"
        [
            "// Statements in B.bravo",
            "__vtable_A#(refToA^.__vtable^).alpha^(A#(refToA^))",
        ]
        "#);
}

#[test]
fn calls_through_pointers_in_methods_use_the_virtual_table_of_the_instance() {
    let source = r#"
            TYPE Box : STRUCT
                target: REFERENCE TO A;
            END_STRUCT END_TYPE

            FUNCTION_BLOCK A
                METHOD foo
                END_METHOD

                PROPERTY_GET prop: INT
                END_PROPERTY
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK B
                VAR
                    refA: REFERENCE TO A;
                    ptrA: POINTER TO A;
                    refBox: REFERENCE TO Box;
                    x: INT;
                END_VAR

                METHOD foo
                END_METHOD

                METHOD bravo
                    refA.foo();
                    ptrA^.foo();
                    x := ptrA^.prop;
                    refBox.target();
                    foo();
                END_METHOD

                refA.foo();
            END_FUNCTION_BLOCK

            FUNCTION main
                VAR
                    refBox: REFERENCE TO Box;
                END_VAR

                refBox.target();
            END_FUNCTION
        "#;

    insta::assert_debug_snapshot!(lower_statements(source, &["B", "B.bravo", "main"]), @r#"
        [
            "// Statements in B",
            "__vtable_A#(refA.__vtable^).foo^(A#(refA))",
            "// Statements in B.bravo",
            "__vtable_A#(refA.__vtable^).foo^(A#(refA))",
            "__vtable_A#(ptrA^.__vtable^).foo^(A#(ptrA^))",
            "x := __vtable_A#(ptrA^.__vtable^).__get_prop^(A#(ptrA^))",
            "__vtable_A#(refBox.target.__vtable^).__body^(refBox.target)",
            "__vtable_B#(THIS^.__vtable^).foo^(B#(THIS^))",
            "// Statements in main",
            "__main_refBox__ctor(refBox)",
            "__vtable_A#(refBox.target.__vtable^).__body^(refBox.target)",
        ]
        "#);
}
