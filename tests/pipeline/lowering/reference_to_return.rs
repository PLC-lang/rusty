use driver::parse_and_annotate;
use insta::assert_snapshot;
use plc_ast::{
    ast::{ArgumentProperty, LinkageType, VariableBlockType},
    ser::AstSerializer,
};
use plc_source::SourceCode;

#[test]
fn reference_to_function_is_lowered_to_void_with_temporary_return() {
    let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR
                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR
                tmpVal := 11;
                refVal REF= tmpVal;
                refVal REF= referenceFunc(refVal);
                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    /*
        Lowered code:
        ```ST
        FUNCTION referenceFunc
            VAR_INPUT
                __referenceFunc_return_val : REFERENCE TO INT;
                in	: REFERENCE TO INT;
            END_VAR
            in := in + 1;
            __referenceFunc_return_val := in;
        END_FUNCTION

        FUNCTION main
            VAR
                refVal : REFERENCE TO INT;
                conVal : INT;
                tmpVal : INT;
            END_VAR
            VAR_TEMP
                __referenceFunc_return_val : REFERENCE TO INT;
                __referenceFunc_return_val_store : INT;
            END_VAR
            tmpVal := 11;
            refVal REF= tmpVal;
            __referenceFunc_return_val REF= __referenceFunc_return_val_store;
            referenceFunc(__referenceFunc_return_val, refVal);
            refVal REF= __referenceFunc_return_val;
            conVal := refVal;
        END_FUNCTION
        ```
    */

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let pous = &unit.pous;
    let implementations = &unit.implementations;

    // 1. Function "referenceFunc" should now have no return type after lowering
    let ref_func_pou =
        pous.iter().find(|i| i.name == "referenceFunc").expect("referenceFunc pou should exist");

    assert_eq!(ref_func_pou.return_type, None);

    // 2. Function "referenceFunc" should have a new `VAR_INPUT` variable: `__referenceFunc_return_val`
    let ref_func_var_in_out_block = ref_func_pou
        .variable_blocks
        .iter()
        .find(|p| p.kind == VariableBlockType::Input(ArgumentProperty::ByVal))
        .expect("referenceFunc inout block should exist");

    assert_snapshot!(AstSerializer::format_variable_block(ref_func_var_in_out_block, unit), @"
        VAR_INPUT
            __referenceFunc_return_val : REFERENCE TO INT;
            in : REFERENCE TO INT;
        END_VAR
        ");

    // 3. Function "referenceFunc" should now assign the return value to `__referenceFunc_return_val` as the final statement
    let ref_func_implementation = implementations
        .iter()
        .find(|i| i.name == "referenceFunc")
        .expect("referenceFunc implementation should exist");

    let ref_func_ret_statement =
        &ref_func_implementation.statements[ref_func_implementation.statements.len() - 1];
    assert_snapshot!(AstSerializer::format(ref_func_ret_statement), @"__referenceFunc_return_val := in");

    // 4. Function "main" should now have a new `VAR_TEMP` variable: `__referenceFunc_return_val`
    let main_pou = pous.iter().find(|i| i.name == "main").expect("main pou should exist");

    let main_temp_block = main_pou
        .variable_blocks
        .iter()
        .find(|p| p.kind == VariableBlockType::Temp)
        .expect("main temp block should exist");

    assert_snapshot!(AstSerializer::format_variable_block(main_temp_block, unit), @"
        VAR_TEMP
            __referenceFunc_return_val_1 : REFERENCE TO INT;
            __referenceFunc_return_val_store_1 : INT;
        END_VAR
        ");

    // 5. Function "main" should lower `refVal REF= referenceFunc(refVal);`
    // Into three statements:
    //   `__referenceFunc_return_val REF= __referenceFunc_return_val_store;`
    //   `referenceFunc(__referenceFunc_return_val, refVal);`
    //   `refVal REF= __referenceFunc_return_val;`
    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 11;
        refVal REF= tmpVal;
        __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
        referenceFunc(__referenceFunc_return_val_1, refVal);
        refVal REF= __referenceFunc_return_val_1;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_called_twice() {
    let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refA   : REFERENCE TO INT;
                    refB   : REFERENCE TO INT;
                    valA   : INT;
                    valB   : INT;
                    tmpA   : INT;
                    tmpB   : INT;
                END_VAR

                tmpA := 10;
                tmpB := 20;
                refA REF= tmpA;
                refB REF= tmpB;

                refA REF= referenceFunc(refA);
                refB REF= referenceFunc(refB);

                valA := refA;
                valB := refB;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refA__ctor(refA);
        __main_refB__ctor(refB);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        __main__referenceFunc_return_val_2__ctor(__referenceFunc_return_val_2);
        tmpA := 10;
        tmpB := 20;
        refA REF= tmpA;
        refB REF= tmpB;
        __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
        referenceFunc(__referenceFunc_return_val_1, refA);
        refA REF= __referenceFunc_return_val_1;
        __referenceFunc_return_val_2 REF= __referenceFunc_return_val_store_2;
        referenceFunc(__referenceFunc_return_val_2, refB);
        refB REF= __referenceFunc_return_val_2;
        valA := refA;
        valB := refB;
        ");
}

#[test]
fn reference_to_return_inside_case() {
    let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                    sel    : INT := 1;
                END_VAR

                tmpVal := 10;
                refVal REF= tmpVal;

                CASE sel OF
                    1:
                        refVal REF= referenceFunc(refVal);
                    2:
                        tmpVal := 99;
                END_CASE;

                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        sel := 1;
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 10;
        refVal REF= tmpVal;
        CASE sel OF
            1:
                __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
                referenceFunc(__referenceFunc_return_val_1, refVal);
                refVal REF= __referenceFunc_return_val_1;
            2:
                tmpVal := 99
        END_CASE;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_inside_for_loop() {
    let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                    i      : INT;
                END_VAR

                tmpVal := 0;
                refVal REF= tmpVal;

                FOR i := 1 TO 5 DO
                    refVal REF= referenceFunc(refVal);
                END_FOR;

                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 0;
        refVal REF= tmpVal;
        alloca __ran_once_0: BOOL;
        alloca __is_incrementing_0: BOOL;
        alloca __next_0: LINT;
        i := 1;
        __is_incrementing_0 := TRUE;
        WHILE TRUE DO
            __next_0 := i
            IF __ran_once_0 THEN
                __next_0 := __next_0 + 1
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
            __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
            referenceFunc(__referenceFunc_return_val_1, refVal);
            refVal REF= __referenceFunc_return_val_1;
        END_WHILE;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_inside_if() {
    let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                    flag   : BOOL := TRUE;
                END_VAR

                tmpVal := 11;
                refVal REF= tmpVal;

                IF flag THEN
                    refVal REF= referenceFunc(refVal);
                END_IF;

                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        flag := TRUE;
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 11;
        refVal REF= tmpVal;
        IF flag THEN
            __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
            referenceFunc(__referenceFunc_return_val_1, refVal);
            refVal REF= __referenceFunc_return_val_1;
        END_IF;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_inside_while_loop() {
    let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 0;
                refVal REF= tmpVal;

                WHILE tmpVal < 3 DO
                    refVal REF= referenceFunc(refVal);
                END_WHILE;

                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 0;
        refVal REF= tmpVal;
        WHILE TRUE DO
            IF NOT tmpVal < 3 THEN
                EXIT;
            END_IF
            __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
            referenceFunc(__referenceFunc_return_val_1, refVal);
            refVal REF= __referenceFunc_return_val_1;
        END_WHILE;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_multiple_different_functions() {
    let src: SourceCode = r#"
            FUNCTION addOne : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                addOne REF= in;
            END_FUNCTION

            FUNCTION doubleIt : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in * 2;
                doubleIt REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 5;
                refVal REF= tmpVal;
                refVal REF= addOne(refVal);
                refVal REF= doubleIt(refVal);
                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__addOne_return_val_1__ctor(__addOne_return_val_1);
        __main__doubleIt_return_val_1__ctor(__doubleIt_return_val_1);
        tmpVal := 5;
        refVal REF= tmpVal;
        __addOne_return_val_1 REF= __addOne_return_val_store_1;
        addOne(__addOne_return_val_1, refVal);
        refVal REF= __addOne_return_val_1;
        __doubleIt_return_val_1 REF= __doubleIt_return_val_store_1;
        doubleIt(__doubleIt_return_val_1, refVal);
        refVal REF= __doubleIt_return_val_1;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_nested_call() {
    let src: SourceCode = r#"
            FUNCTION addOne : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                addOne REF= in;
            END_FUNCTION

            FUNCTION doubleIt : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in * 2;
                doubleIt REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 5;
                refVal REF= tmpVal;
                refVal REF= doubleIt(addOne(refVal));
                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__doubleIt_return_val_1__ctor(__doubleIt_return_val_1);
        __main__addOne_return_val_1__ctor(__addOne_return_val_1);
        tmpVal := 5;
        refVal REF= tmpVal;
        __doubleIt_return_val_1 REF= __doubleIt_return_val_store_1;
        __addOne_return_val_1 REF= __addOne_return_val_store_1;
        addOne(__addOne_return_val_1, refVal);
        doubleIt(__doubleIt_return_val_1, __addOne_return_val_1);
        refVal REF= __doubleIt_return_val_1;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_double_nested_call() {
    let src: SourceCode = r#"
            FUNCTION addOne : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                addOne REF= in;
            END_FUNCTION

            FUNCTION doubleIt : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in * 2;
                doubleIt REF= in;
            END_FUNCTION

            FUNCTION tripleIt : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in * 3;
                tripleIt REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 5;
                refVal REF= tmpVal;
                refVal REF= tripleIt(doubleIt(addOne(refVal)));
                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__tripleIt_return_val_1__ctor(__tripleIt_return_val_1);
        __main__doubleIt_return_val_1__ctor(__doubleIt_return_val_1);
        __main__addOne_return_val_1__ctor(__addOne_return_val_1);
        tmpVal := 5;
        refVal REF= tmpVal;
        __tripleIt_return_val_1 REF= __tripleIt_return_val_store_1;
        __doubleIt_return_val_1 REF= __doubleIt_return_val_store_1;
        __addOne_return_val_1 REF= __addOne_return_val_store_1;
        addOne(__addOne_return_val_1, refVal);
        doubleIt(__doubleIt_return_val_1, __addOne_return_val_1);
        tripleIt(__tripleIt_return_val_1, __doubleIt_return_val_1);
        refVal REF= __tripleIt_return_val_1;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_not_last_statement() {
    let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR
                VAR
                    dummy : INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
                dummy := 0; // this is the last statement, so the REF= above won't be lowered
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 11;
                refVal REF= tmpVal;
                refVal REF= referenceFunc(refVal);
                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 11;
        refVal REF= tmpVal;
        __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
        referenceFunc(__referenceFunc_return_val_1, refVal);
        refVal REF= __referenceFunc_return_val_1;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_return_standalone_call() {
    let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 11;
                refVal REF= tmpVal;

                // Call without capturing the return - should still compile & run with the
                // rewritten void signature (the side effect on `in` still matters)
                referenceFunc(refVal);

                conVal := refVal;
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let main_implementation =
        implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

    let ref_eq_call_func_statement = &main_implementation.statements;
    assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 11;
        refVal REF= tmpVal;
        __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
        referenceFunc(__referenceFunc_return_val_1, refVal);
        __referenceFunc_return_val_1;
        conVal := refVal;
        ");
}

#[test]
fn reference_to_property_is_lowered_to_void_with_temporary_return() {
    let src: SourceCode = r#"
            PROGRAM test
            VAR
                fb : fb;
                y : INT;
            END_VAR

            y := fb.myStructuredVar.x;

            END_PROGRAM
            FUNCTION_BLOCK fb
            VAR
                _myStructuredVar : structuredTypeOrFb;
            END_VAR

            PROPERTY_GET myStructuredVar : REFERENCE TO structuredTypeOrFb
                myStructuredVar REF= _myStructuredVar;
            END_PROPERTY

            END_FUNCTION_BLOCK

            TYPE structuredTypeOrFb :
                STRUCT
                    x	: INT := 42;
                END_STRUCT
            END_TYPE
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let pous = &unit.pous;
    let implementations = &unit.implementations;

    let method = pous
        .iter()
        .find(|i| i.name == "fb.__get_myStructuredVar")
        .expect("__get_myStructuredVar pou should exist");

    assert_eq!(method.return_type, None);

    let input_block = method
        .variable_blocks
        .iter()
        .find(|p| p.kind == VariableBlockType::Input(ArgumentProperty::ByVal))
        .expect("__get_myStructuredVar inout block should exist");

    assert_snapshot!(AstSerializer::format_variable_block(input_block, unit), @"
        VAR_INPUT
            __fb___get_myStructuredVar_return_val : REFERENCE TO structuredTypeOrFb;
        END_VAR
        ");

    let implementation = implementations
        .iter()
        .find(|i| i.name == "fb.__get_myStructuredVar")
        .expect("__get_myStructuredVar implementation should exist");

    assert_snapshot!(AstSerializer::format_nodes(&implementation.statements), @"
        __fb.__get_myStructuredVar_myStructuredVar__ctor(myStructuredVar);
        __fb___get_myStructuredVar_return_val := _myStructuredVar;
        ");

    let test_method = pous.iter().find(|i| i.name == "test").expect("test pou should exist");

    let test_temp_block = test_method
        .variable_blocks
        .iter()
        .find(|p| p.kind == VariableBlockType::Temp)
        .expect("test temp block should exist");

    assert_snapshot!(AstSerializer::format_variable_block(test_temp_block, unit), @"
        VAR_TEMP
            __fb___get_myStructuredVar_return_val_1 : REFERENCE TO structuredTypeOrFb;
            __fb___get_myStructuredVar_return_val_store_1 : structuredTypeOrFb;
        END_VAR
        ");

    let test_implementation =
        implementations.iter().find(|i| i.name == "test").expect("test implementation should exist");

    assert_snapshot!(AstSerializer::format_nodes(&test_implementation.statements), @"
        __test__fb___get_myStructuredVar_return_val_1__ctor(__fb___get_myStructuredVar_return_val_1);
        structuredTypeOrFb__ctor(__fb___get_myStructuredVar_return_val_store_1);
        __fb___get_myStructuredVar_return_val_1 REF= __fb___get_myStructuredVar_return_val_store_1;
        fb.__get_myStructuredVar(__fb___get_myStructuredVar_return_val_1);
        y := __fb___get_myStructuredVar_return_val_1.x;
        ");
}

#[test]
fn reference_to_property_is_lowered_to_void_with_temporary_return_inside_call() {
    let src: SourceCode = r#"
            {external}
            FUNCTION printf : DINT
            VAR_IN_OUT
                format: STRING;
            END_VAR
            VAR_INPUT
                args: ...;
            END_VAR
            END_FUNCTION

            PROGRAM test
            VAR
                fb : fb;
                tempStruct_store : structuredTypeOrFb;
                tempStruct : REFERENCE TO structuredTypeOrFb;
            END_VAR

            tempStruct REF= tempStruct_store;
            tempStruct.x := 51;

            fb.myStructuredVar := tempStruct;
            printf('%d$N', fb.myStructuredVar.x);

            END_PROGRAM
            FUNCTION_BLOCK fb
            VAR
                _myStructuredVar : structuredTypeOrFb;
            END_VAR

            PROPERTY_GET myStructuredVar : REFERENCE TO structuredTypeOrFb
                myStructuredVar REF= _myStructuredVar;
            END_PROPERTY

            PROPERTY_SET myStructuredVar : REFERENCE TO structuredTypeOrFb
                _myStructuredVar := myStructuredVar;
            END_PROPERTY

            END_FUNCTION_BLOCK

            TYPE structuredTypeOrFb :
                STRUCT
                    x	: INT := 42;
                END_STRUCT
            END_TYPE
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;

    let set_implementation = implementations
        .iter()
        .find(|i| i.name == "fb.__set_myStructuredVar")
        .expect("fb.__set_myStructuredVar implementation should exist");

    assert_snapshot!(AstSerializer::format_nodes(&set_implementation.statements), @"_myStructuredVar := myStructuredVar;");

    let get_implementation = implementations
        .iter()
        .find(|i| i.name == "fb.__get_myStructuredVar")
        .expect("fb.__get_myStructuredVar implementation should exist");

    assert_snapshot!(AstSerializer::format_nodes(&get_implementation.statements), @"
        __fb.__get_myStructuredVar_myStructuredVar__ctor(myStructuredVar);
        __fb___get_myStructuredVar_return_val := _myStructuredVar;
        ");

    let test_implementation =
        implementations.iter().find(|i| i.name == "test").expect("test implementation should exist");

    assert_snapshot!(AstSerializer::format_nodes(&test_implementation.statements), @"
        __test__fb___get_myStructuredVar_return_val_1__ctor(__fb___get_myStructuredVar_return_val_1);
        structuredTypeOrFb__ctor(__fb___get_myStructuredVar_return_val_store_1);
        tempStruct REF= tempStruct_store;
        tempStruct.x := 51;
        fb.__set_myStructuredVar(tempStruct);
        __fb___get_myStructuredVar_return_val_1 REF= __fb___get_myStructuredVar_return_val_store_1;
        fb.__get_myStructuredVar(__fb___get_myStructuredVar_return_val_1);
        printf('%d
        ', __fb___get_myStructuredVar_return_val_1.x);
        ");
}

#[test]
fn reference_to_property_is_lowered_to_void_with_temporary_return_inside_call_if_chained() {
    let src: SourceCode = r#"
            {external}
            FUNCTION printf : DINT
            VAR_IN_OUT
                format: STRING;
            END_VAR
            VAR_INPUT
                args: ...;
            END_VAR
            END_FUNCTION

            PROGRAM test
            VAR
                fb : fb;
                y : INT;
                tempStruct_store : structuredTypeOrFb;
                tempStruct2_store : structuredTypeOrFb2;
                tempStruct : REFERENCE TO structuredTypeOrFb;
            END_VAR

            y := 51;
            tempStruct2_store.x REF= y;
            tempStruct_store.subType REF= tempStruct2_store;
            tempStruct REF= tempStruct_store;

            fb.myStructuredVar := tempStruct;
            printf('%d$N', fb.myStructuredVar.subType.x);

            END_PROGRAM
            FUNCTION_BLOCK fb
            VAR
                _myStructuredVar : structuredTypeOrFb;
            END_VAR

            PROPERTY_GET myStructuredVar : REFERENCE TO structuredTypeOrFb
                myStructuredVar REF= _myStructuredVar;
            END_PROPERTY

            PROPERTY_SET myStructuredVar : REFERENCE TO structuredTypeOrFb
                _myStructuredVar := myStructuredVar;
            END_PROPERTY

            END_FUNCTION_BLOCK

            TYPE structuredTypeOrFb :
                STRUCT
                    subType	: REFERENCE TO structuredTypeOrFb2;
                END_STRUCT
            END_TYPE

            TYPE structuredTypeOrFb2 :
                STRUCT
                    x : REFERENCE TO INT;
                END_STRUCT
            END_TYPE
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;
    let test_implementation =
        implementations.iter().find(|i| i.name == "test").expect("test implementation should exist");

    assert_snapshot!(AstSerializer::format_nodes(&test_implementation.statements), @"
        __test__fb___get_myStructuredVar_return_val_1__ctor(__fb___get_myStructuredVar_return_val_1);
        structuredTypeOrFb__ctor(__fb___get_myStructuredVar_return_val_store_1);
        y := 51;
        tempStruct2_store.x REF= y;
        tempStruct_store.subType REF= tempStruct2_store;
        tempStruct REF= tempStruct_store;
        fb.__set_myStructuredVar(tempStruct);
        __fb___get_myStructuredVar_return_val_1 REF= __fb___get_myStructuredVar_return_val_store_1;
        fb.__get_myStructuredVar(__fb___get_myStructuredVar_return_val_1);
        printf('%d
        ', __fb___get_myStructuredVar_return_val_1.subType.x);
        ");
}

#[test]
fn reference_to_property_is_lowered_to_void_with_temporary_return_correctly_with_colliding_methods() {
    let src: SourceCode = r#"
            {external}
            FUNCTION printf : DINT
            VAR_IN_OUT
                format: STRING;
            END_VAR
            VAR_INPUT
                args: ...;
            END_VAR
            END_FUNCTION

            PROGRAM test
                VAR
                    fb1 : fb1;
                    fb1_value_store : INT;

                    fb2 : fb2;
                    fb2_value_store : STRING;
                END_VAR

                fb1_value_store := 51;
                fb1.value := fb1_value_store;

                fb2_value_store := 'Hello';
                fb2.value := fb2_value_store;

                // CHECK: FB1-Value: 51
                printf('FB1-Value: %d$N', fb1.value);

                // CHECK: FB2-Value: Hello
                printf('FB2-Value: %d$N', fb2.value);
            END_PROGRAM

            // Integer Container
            FUNCTION_BLOCK fb1
                VAR
                    _value	: INT;
                END_VAR

                PROPERTY_GET value : REFERENCE TO INT
                    value REF= _value;
                END_PROPERTY

                PROPERTY_SET value : REFERENCE TO INT
                    _value := value;
                END_PROPERTY
            END_FUNCTION_BLOCK

            // String Container
            FUNCTION_BLOCK fb2
                VAR
                    _value	: STRING;
                END_VAR

                PROPERTY_GET value : REFERENCE TO STRING
                    value REF= _value;
                END_PROPERTY

                PROPERTY_SET value : REFERENCE TO STRING
                    _value := value;
                END_PROPERTY
            END_FUNCTION_BLOCK
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let implementations = &unit.implementations;
    let test_implementation =
        implementations.iter().find(|i| i.name == "test").expect("test implementation should exist");

    assert_snapshot!(AstSerializer::format_nodes(&test_implementation.statements), @"
        __test__fb1___get_value_return_val_1__ctor(__fb1___get_value_return_val_1);
        __test__fb2___get_value_return_val_1__ctor(__fb2___get_value_return_val_1);
        fb1_value_store := 51;
        fb1.__set_value(fb1_value_store);
        fb2_value_store := 'Hello';
        fb2.__set_value(fb2_value_store);
        __fb1___get_value_return_val_1 REF= __fb1___get_value_return_val_store_1;
        fb1.__get_value(__fb1___get_value_return_val_1);
        printf('FB1-Value: %d
        ', __fb1___get_value_return_val_1);
        __fb2___get_value_return_val_1 REF= __fb2___get_value_return_val_store_1;
        fb2.__get_value(__fb2___get_value_return_val_1);
        printf('FB2-Value: %d
        ', __fb2___get_value_return_val_1);
        ");
}

#[test]
fn generated_return_types_take_the_linkage_of_their_pou() {
    let src: SourceCode = r#"
            {external}
            FUNCTION externalFunc : REFERENCE TO INT
                VAR_INPUT
                    in : REFERENCE TO INT;
                END_VAR
            END_FUNCTION

            FUNCTION main
                VAR
                    refVal : REFERENCE TO INT;
                END_VAR
                refVal REF= externalFunc(refVal);
            END_FUNCTION
            "#
    .into();

    let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
    let unit = &project.units[0].get_unit();
    let linkage_of = |name: &str| {
        unit.user_types
            .iter()
            .find(|it| it.data_type.get_name() == Some(name))
            .map(|it| it.linkage)
            .expect("generated type should exist")
    };

    assert_eq!(linkage_of("__externalFunc__externalFunc_return_val"), LinkageType::External);
    assert_eq!(linkage_of("__main__externalFunc_return_val_1"), LinkageType::Internal);
}
