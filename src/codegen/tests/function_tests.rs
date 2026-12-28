use crate::codegen::test_utils::codegen;
use plc_util::filtered_assert_snapshot;
#[test]
fn var_output_in_function_call() {
    let result = codegen(
        r#"FUNCTION func : DINT
            VAR_OUTPUT  o   : INT;      END_VAR
            o := 6;
            func := 4;
        END_FUNCTION

        PROGRAM main
            VAR
                x : INT := 4;
            END_VAR

            func(o => x);
        END_PROGRAM
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
#[ignore = "duplicate"]
fn on_functions_var_in_out_should_be_passed_as_a_pointer() {
    let result = codegen(
        r#"
        FUNCTION bump : DINT
            VAR_IN_OUT  v  : SINT;      END_VAR
            bump := v;
            v := 7;
        END_FUNCTION
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn on_functions_var_output_should_be_passed_as_a_pointer() {
    let result = codegen(
        r#"
        FUNCTION bump : DINT
            VAR_OUTPUT  v  : SINT;      END_VAR
            bump := 1;
            v := 2;
        END_FUNCTION
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn member_variables_in_body() {
    let result = codegen(
        r#"FUNCTION func : DINT
            VAR_INPUT   i   : INT := 6 END_VAR
            VAR_IN_OUT  io  : SINT;      END_VAR
            VAR_OUTPUT  o   : LINT;      END_VAR
            VAR         v   : INT := 1; END_VAR
            VAR_TEMP    vt  : INT := 2; END_VAR

            func := i * io - o + v * vt;
        END_FUNCTION
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn simple_call() {
    let result = codegen(
        r#"FUNCTION func : DINT
            VAR_INPUT x : DINT; END_VAR
        END_FUNCTION

        PROGRAM main
            VAR a : DINT; END_VAR

            func(a);
            func(1);
            func(1+a);
        END_PROGRAM
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn passing_a_string_to_a_function() {
    let result = codegen(
        r#"FUNCTION func : DINT
            VAR_INPUT x : STRING[5]; END_VAR
        END_FUNCTION

        PROGRAM main
            VAR a : STRING[5]; END_VAR

            func(a);
            func('12345');
        END_PROGRAM
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn passing_a_string_to_a_function_as_reference() {
    let result = codegen(
        r#"FUNCTION func : DINT
            VAR_INPUT {ref} x : STRING[5]; END_VAR
        END_FUNCTION

        PROGRAM main
            VAR a : STRING[5]; END_VAR

            func(a);
            func('12345');
        END_PROGRAM
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn passing_arguments_to_functions_by_ref_and_val() {
    let result = codegen(
        r#"FUNCTION func : DINT
        VAR_INPUT {ref}
            byRef1 : INT;
            byRef2 : DINT;
        END_VAR
        VAR_INPUT
            byVal1 : INT;
            byVal2 : DINT;
        END_VAR
            func := byRef1 * byRef2 * byVal1 * byRef2;
        END_FUNCTION

        PROGRAM main
            func(1, 2, 3, 4); // 1 and 2 by ref, 3 and 4 by val
        END_PROGRAM
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn autocast_argument_literals_for_function_call() {
    let result = codegen(
        r#"FUNCTION func : DINT
        VAR_INPUT {ref}
            byInt1 : SINT;
            byInt2 : INT;
            byInt3 : DINT;
            byInt4 : LINT;
            byReal1 : REAL;
            byReal2 : LREAL;
        END_VAR
            func := 1;
        END_FUNCTION
        PROGRAM main
            // Check if up- and downcasting works; the IR should not need additional instructions other
            // than a `alloca` and `store` instruction for their actual types, i.e. no casting needed
            func(DINT#1, DINT#2, SINT#3, DINT#4, LREAL#5.0, REAL#6.0);
        END_PROGRAM
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn bitcast_argument_references_for_function_call() {
    let result = codegen(
        r#"
        FUNCTION fn_sint : SINT
            VAR_INPUT {ref}
                in_ref : SINT;
            END_VAR
            VAR_IN_OUT
                in_out : SINT;
            END_VAR
        END_FUNCTION
        FUNCTION fn_lint : LINT
            VAR_INPUT {ref}
                in_ref : LINT;
            END_VAR
            VAR_IN_OUT
                in_out : LINT;
            END_VAR
        END_FUNCTION

        FUNCTION fn_real : LINT
            VAR_INPUT {ref}
                in_ref : REAL;
            END_VAR
            VAR_IN_OUT
                in_out : REAL;
            END_VAR
        END_FUNCTION

        FUNCTION fn_lreal : LINT
            VAR_INPUT {ref}
                in_ref : LREAL;
            END_VAR
            VAR_IN_OUT
                in_out : LREAL;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                var1_sint, var2_sint : SINT := 1;
                var1_int,  var2_int : INT := 2;
                var1_dint, var2_dint : DINT := 3;
                var1_lint, var2_lint : LINT := 4;
                var1_real, var2_real : REAL := 5.0;
                var1_lreal, var2_lreal : LREAL := 6.0;
            END_VAR

            // Check if up- and downcasting (= bitcasts) works for **integers** references
            fn_sint(var1_sint, var2_sint);
            fn_sint(var1_int,  var2_int);
            fn_sint(var1_dint, var2_dint);
            fn_sint(var1_lint, var2_lint);

            fn_lint(var1_sint, var2_sint);
            fn_lint(var1_int,  var2_int);
            fn_lint(var1_dint, var2_dint);
            fn_lint(var1_lint, var2_lint);

            // Check if up- and downcasting (= bitcasts) works for **float** references
            fn_real(var1_real,  var2_real);
            fn_real(var1_lreal, var2_lreal);
            fn_lreal(var1_real,  var2_real);
            fn_lreal(var1_lreal, var2_lreal);
        END_PROGRAM"#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn literal_string_argument_passed_by_ref() {
    let result = codegen(
        "
        @EXTERNAL
        FUNCTION func : STRING
            VAR_INPUT {ref}
                in : STRING;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                res : STRING;
            END_VAR

            res := func('hello');
        END_PROGRAM
    ",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn function_with_varargs_called_in_program() {
    let result = codegen(
        "
        @EXTERNAL
        FUNCTION foo : DINT
        VAR_INPUT
          args : ...;
        END_VAR
        END_FUNCTION

        PROGRAM prg
        VAR
        x : DINT;
        END_VAR
        x := foo(FALSE, 3, (x + 1));
        END_PROGRAM
        ",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn unsized_varargs_bitaccess_xor_bool_is_promoted_to_i32() {
    // A bit-access XOR expression passed to a variadic must be promoted to i32.
    // Without promotion the i1 result can be clobbered by a subsequent call
    // (e.g. MUX), producing a different value when the same expression is
    // printed a second time.
    let result = codegen(
        "
        @EXTERNAL
        FUNCTION printf : DINT
        VAR_INPUT {ref}
          str : STRING;
        END_VAR
        VAR_INPUT
          args : ...;
        END_VAR
        END_FUNCTION

        FUNCTION foo
        VAR
            vTrue    : BOOL := TRUE;
            arrLword : LWORD := 16#abcdefabcdefabcd;
        END_VAR
            printf('%u', arrLword.%x27 XOR vTrue);
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn unsized_varargs_bool_args_are_promoted_to_i32() {
    // BOOL and boolean expressions must be zero-extended to i32 when passed as
    // unsized variadic arguments (C default argument promotion). Without the
    // promotion an i1/i8 value reaches printf and produces 255/254 at -Onone.
    let result = codegen(
        "
        @EXTERNAL
        FUNCTION printf : DINT
        VAR_INPUT {ref}
          str : STRING;
        END_VAR
        VAR_INPUT
          args : ...;
        END_VAR
        END_FUNCTION

        PROGRAM prg
        VAR
            vTrue  : BOOL := TRUE;
            vFalse : BOOL := FALSE;
        END_VAR
            printf('%u', FALSE);
            printf('%u', TRUE);
            printf('%u', NOT FALSE);
            printf('%u', NOT TRUE);
            printf('%u', TRUE AND FALSE);
            printf('%u', NOT (TRUE AND FALSE));
            printf('%u', vFalse);
            printf('%u', vTrue);
            printf('%u', NOT vFalse);
            printf('%u', NOT vTrue);
            printf('%u', NOT (vTrue AND vFalse));
        END_PROGRAM
        ",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn function_with_sized_varargs_called_in_program() {
    let result = codegen(
        "
        @EXTERNAL
        FUNCTION foo : DINT
        VAR_INPUT
          args : {sized} DINT...;
        END_VAR
        END_FUNCTION

        PROGRAM prg
        VAR
        x : DINT;
        END_VAR
        x := foo(0, 3, (x + 1));
        END_PROGRAM
        ",
    );

    // The function definition contains a size and pointer for the parameters
    // The parameters are stored in a local vector (allocated in place)
    // Function call with 3 as first parameter (size) and the arguments array as pointer
    filtered_assert_snapshot!(result);
}

#[test]
fn function_with_ref_sized_string_varargs_called_in_program() {
    let result = codegen(
        "
        {external}
        FUNCTION foo : DINT
        VAR_INPUT {ref}
          args : {sized} STRING...;
        END_VAR
        END_FUNCTION

        PROGRAM prg
        VAR
        x : DINT;
        END_VAR
        x := foo('a', 'abc', 'abcdef');
        END_PROGRAM
        ",
    );

    // The function definition contains a size and pointer for the parameters
    // The parameters are stored in a local vector (allocated in place)
    // Function call with 3 as first parameter (size) and the arguments array as pointer
    filtered_assert_snapshot!(result);
}

#[test]
fn return_variable_in_nested_call() {
    // GIVEN a call statement where we take the adr of the return-variable
    let src = "
        FUNCTION main : DINT
            VAR
                x1, x2 : DINT;
            END_VAR
            x1 := SMC_Read(
                        ValAddr := ADR(main));
        END_FUNCTION

        FUNCTION SMC_Read : DINT
            VAR_INPUT
                ValAddr : LWORD;
            END_VAR
        END_FUNCTION
          ";

    // we want a call passing the return-variable as apointer (actually the adress as a LWORD)
    filtered_assert_snapshot!(codegen(src));
}

#[test]
fn argument_fed_by_ref_then_by_val() {
    let result = codegen(
        "
        TYPE MyType : ARRAY[1..5] OF DWORD; END_TYPE

        FUNCTION main : DINT
            VAR
                arr : MyType;
            END_VAR

            fn_by_ref(arr);
        END_FUNCTION

        FUNCTION fn_by_ref : DINT
            VAR_IN_OUT
                arg_by_ref : MyType;
            END_VAR

            fn_by_val(arg_by_ref);
        END_FUNCTION

        FUNCTION fn_by_val : DINT
            VAR_INPUT
                arg_by_val : MyType;
            END_VAR
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result)
}

#[test]
fn function_call_with_array_access() {
    let result = codegen(
        "
        FUNCTION foo : ARRAY[1..5] OF DINT
            foo := [5, 4, 3, 2, 1];
        END_FUNCTION

        FUNCTION main
            VAR
                value : DINT;
            END_VAR

            value := foo()[3];
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result)
}

#[test]
fn function_output_should_be_cast_if_needed() {
    let result = codegen(
        "
        FUNCTION libFunction : INT
        VAR_INPUT
            inVar1 : INT;
            inVar2 : REAL;
        END_VAR
        VAR_OUTPUT
            result : REAL;
        END_VAR
        END_FUNCTION

        PROGRAM mainProg
            VAR
                i1 : INT;
            END_VAR

            libFunction(
                inVar1 := 0,
                inVar2 := 0.0,
                result => i1
            );
        END_PROGRAM
       ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %mainProg = type { i16 }

    @mainProg_instance = global %mainProg zeroinitializer

    define i16 @libFunction(i16 %0, float %1, ptr %2) {
    entry:
      %libFunction = alloca i16, align [filtered]
      %inVar1 = alloca i16, align [filtered]
      store i16 %0, ptr %inVar1, align [filtered]
      %inVar2 = alloca float, align [filtered]
      store float %1, ptr %inVar2, align [filtered]
      %result = alloca ptr, align [filtered]
      store ptr %2, ptr %result, align [filtered]
      store i16 0, ptr %libFunction, align [filtered]
      %3 = load ptr, ptr %result, align [filtered]
      store float 0.000000e+00, ptr %3, align [filtered]
      %libFunction_ret = load i16, ptr %libFunction, align [filtered]
      ret i16 %libFunction_ret
    }

    define void @mainProg(ptr %0) {
    entry:
      %i1 = getelementptr inbounds nuw %mainProg, ptr %0, i32 0, i32 0
      %__libFunction_result0 = alloca float, align [filtered]
      call void @llvm.lifetime.start.p0(i64 -1, ptr %__libFunction_result0)
      store float 0.000000e+00, ptr %__libFunction_result0, align [filtered]
      %call = call i16 @libFunction(i16 0, float 0.000000e+00, ptr %__libFunction_result0)
      %load___libFunction_result0 = load float, ptr %__libFunction_result0, align [filtered]
      %1 = fptosi float %load___libFunction_result0 to i16
      store i16 %1, ptr %i1, align [filtered]
      call void @llvm.lifetime.end.p0(i64 -1, ptr %__libFunction_result0)
      ret void
    }

    ; Function Attrs: nocallback nofree nosync nounwind willreturn memory(argmem: readwrite)
    declare void @llvm.lifetime.start.p0(i64 immarg, ptr captures(none)) #0

    ; Function Attrs: nocallback nofree nosync nounwind willreturn memory(argmem: readwrite)
    declare void @llvm.lifetime.end.p0(i64 immarg, ptr captures(none)) #0

    attributes #0 = { nocallback nofree nosync nounwind willreturn memory(argmem: readwrite) }
    "#)
}

#[test]
fn function_block_output_should_be_cast_if_needed() {
    let result = codegen(
        "
        FUNCTION_BLOCK libFunction_fb
        VAR_OUTPUT
            result : REAL;
        END_VAR
        END_FUNCTION_BLOCK

        PROGRAM mainProg
            VAR
                libFunction : libFunction_fb;
                i1 : INT;
            END_VAR

            libFunction(
                result => i1
            );
        END_PROGRAM
       ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %mainProg = type { %libFunction_fb, i16 }
    %libFunction_fb = type { float }

    @mainProg_instance = global %mainProg zeroinitializer

    define void @libFunction_fb(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      %result = getelementptr inbounds nuw %libFunction_fb, ptr %0, i32 0, i32 0
      ret void
    }

    define void @mainProg(ptr %0) {
    entry:
      %libFunction = getelementptr inbounds nuw %mainProg, ptr %0, i32 0, i32 0
      %i1 = getelementptr inbounds nuw %mainProg, ptr %0, i32 0, i32 1
      call void @libFunction_fb(ptr %libFunction)
      %1 = getelementptr inbounds %libFunction_fb, ptr %libFunction, i32 0, i32 0
      %2 = load float, ptr %1, align [filtered]
      %3 = fptosi float %2 to i16
      store i16 %3, ptr %i1, align [filtered]
      ret void
    }
    "#)
}

#[test]
fn function_call_with_references_to_references_lowered() {
    let result = codegen(
        "
        FUNCTION referenceFunc
            VAR_INPUT
                __referenceFunc_return_val : REFERENCE TO INT;
                in	: REFERENCE TO INT;
            END_VAR

            in := in + 1;
            __referenceFunc_return_val REF= in;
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
    ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define void @referenceFunc(ptr %0, ptr %1) {
    entry:
      %__referenceFunc_return_val = alloca ptr, align [filtered]
      store ptr %0, ptr %__referenceFunc_return_val, align [filtered]
      %in = alloca ptr, align [filtered]
      store ptr %1, ptr %in, align [filtered]
      %deref = load ptr, ptr %in, align [filtered]
      %deref1 = load ptr, ptr %in, align [filtered]
      %load_in = load i16, ptr %deref1, align [filtered]
      %2 = sext i16 %load_in to i32
      %tmpVar = add i32 %2, 1
      %3 = trunc i32 %tmpVar to i16
      store i16 %3, ptr %deref, align [filtered]
      %deref2 = load ptr, ptr %in, align [filtered]
      store ptr %deref2, ptr %__referenceFunc_return_val, align [filtered]
      ret void
    }

    define void @main() {
    entry:
      %refVal = alloca ptr, align [filtered]
      %conVal = alloca i16, align [filtered]
      %tmpVal = alloca i16, align [filtered]
      %__referenceFunc_return_val = alloca ptr, align [filtered]
      %__referenceFunc_return_val_store = alloca i16, align [filtered]
      store ptr null, ptr %refVal, align [filtered]
      store i16 0, ptr %conVal, align [filtered]
      store i16 0, ptr %tmpVal, align [filtered]
      store ptr null, ptr %__referenceFunc_return_val, align [filtered]
      store i16 0, ptr %__referenceFunc_return_val_store, align [filtered]
      store i16 11, ptr %tmpVal, align [filtered]
      store ptr %tmpVal, ptr %refVal, align [filtered]
      store ptr %__referenceFunc_return_val_store, ptr %__referenceFunc_return_val, align [filtered]
      %deref = load ptr, ptr %__referenceFunc_return_val, align [filtered]
      %deref1 = load ptr, ptr %refVal, align [filtered]
      call void @referenceFunc(ptr %deref, ptr %deref1)
      %deref2 = load ptr, ptr %__referenceFunc_return_val, align [filtered]
      store ptr %deref2, ptr %refVal, align [filtered]
      %deref3 = load ptr, ptr %refVal, align [filtered]
      %load_refVal = load i16, ptr %deref3, align [filtered]
      store i16 %load_refVal, ptr %conVal, align [filtered]
      ret void
    }
    "#)
}
