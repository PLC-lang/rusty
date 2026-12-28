// Copyright (c) 2020 Ghaith Hachem and Mathias Rieder
use crate::test_utils::tests::codegen;
use plc_util::filtered_assert_snapshot;
#[test]
fn pointers_in_function_return() {
    let result = codegen(
        r#"FUNCTION func : REF_TO INT
        END_FUNCTION"#,
    );
    filtered_assert_snapshot!(result);
}

#[test]
fn structs_in_function_return() {
    let result = codegen(
        r#"
        TYPE myStruct : STRUCT
            x : INT;
            END_STRUCT
        END_TYPE
        FUNCTION func : myStruct
            VAR_OUTPUT
                xxx : myStruct;
            END_VAR
        END_FUNCTION"#,
    );
    filtered_assert_snapshot!(result);
}

#[test]
fn strings_in_function_return() {
    let result = codegen(
        r#"
       FUNCTION func : STRING
            VAR_INPUT
                myout : REF_TO STRING;
            END_VAR

            func := 'hello';
            myout^ := 'hello';
       END_FUNCTION"#,
    );
    filtered_assert_snapshot!(result);
}

#[test]
fn calling_strings_in_function_return() {
    let result = codegen(
        r#"
       FUNCTION func : STRING
            func := 'hello';
       END_FUNCTION

       PROGRAM main
            VAR
                x : STRING;
            END_VAR

            x := func();
       END_PROGRAM
       "#,
    );
    filtered_assert_snapshot!(result);
}

#[test]
fn unary_expressions_can_be_real() {
    let result = codegen(
        r#"
            PROGRAM prg
            VAR
                a,b : REAL;
            END_VAR
                b := -2.0;
                a := -b;
            END_PROGRAM
        "#,
    );
    filtered_assert_snapshot!(result);
}

#[test]
fn type_mix_in_call() {
    let result = codegen(
        "
        FUNCTION foo : INT
        VAR_INPUT
            in : INT;
        END_VAR
        END_FUNCTION
        FUNCTION baz : INT
            foo(1.5);
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn cast_pointer_to_lword() {
    let result = codegen(
        r#"
        FUNCTION baz : INT
            VAR
                ptr_x : POINTER TO INT;
                y : LWORD;
            END_VAR;

            y := ptr_x;
        END_FUNCTION
    "#,
    );

    //should result in normal number-comparisons
    filtered_assert_snapshot!(result);
}

#[test]
fn cast_lword_to_pointer() {
    let result = codegen(
        r#"
        FUNCTION baz : INT
            VAR
                ptr_x : POINTER TO INT;
                y : LWORD;
            END_VAR;

            ptr_x := y;
        END_FUNCTION
    "#,
    );

    //should result in normal number-comparisons
    filtered_assert_snapshot!(result);
}

#[test]
fn cast_between_pointer_types() {
    let result = codegen(
        r#"
        PROGRAM baz
            VAR
                ptr_x : POINTER TO BYTE;
                y : WORD;
            END_VAR;

            ptr_x := REF(y);
        END_PROGRAM
    "#,
    );

    //should result in bitcast conversion when assigning to ptr_x
    filtered_assert_snapshot!(result);
}

#[test]
fn unnecessary_casts_between_pointer_types() {
    let result = codegen(
        r#"
        TYPE MyByte : BYTE; END_TYPE

        PROGRAM baz
            VAR
                ptr : POINTER TO BYTE;
                b : BYTE;
                si : SINT;
                mb : MyByte;
            END_VAR;

            ptr := REF(b); //no cast necessary
            ptr := REF(si); //no cast necessary
            ptr := REF(mb); //no cast necessary
        END_PROGRAM
    "#,
    );

    //should not result in bitcast
    filtered_assert_snapshot!(result);
}

#[test]
fn access_string_via_byte_array() {
    let result = codegen(
        r#"
        TYPE MyByte : BYTE; END_TYPE

        PROGRAM baz
            VAR
                str: STRING[10];
                ptr : POINTER TO BYTE;
                bytes : POINTER TO ARRAY[0..9] OF BYTE;
            END_VAR;

            ptr := REF(str); //bit-cast expected
            bytes := REF(str);
        END_PROGRAM
    "#,
    );

    //should result in bitcasts
    filtered_assert_snapshot!(result);
}

#[test]
fn pointer_arithmetics() {
    // codegen should be successful for binary expression for pointer<->int / int<->pointer / pointer<->pointer
    let result = codegen(
        "
        PROGRAM main
        VAR
            x : INT := 10;
            y : INT := 20;
            pt : REF_TO INT;
        END_VAR
        pt := REF(x);

        (* +/- *)
        pt := pt + 1;
        pt := pt + 1 + 1;
        pt := 1 + pt;
        pt := pt - y;
        pt := 1 + pt + 1;
        pt := pt - y - 1;
        pt := 1 + 1 + pt ;
        pt := y + pt - y ;
        pt := y + y + pt ;
        END_PROGRAM
        ",
    );
    filtered_assert_snapshot!(result);
}

#[test]
fn pointer_index_access_steps_by_the_element_type() {
    let result = codegen(
        "
        FUNCTION main
        VAR
            p : POINTER TO DINT;
            i : UINT;
        END_VAR
            p[i] := p[-1];
        END_FUNCTION
        ",
    );
    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define void @main() {
    entry:
      %p = alloca ptr, align [filtered]
      %i = alloca i16, align [filtered]
      store ptr null, ptr %p, align [filtered]
      store i16 0, ptr %i, align [filtered]
      %deref = load ptr, ptr %p, align [filtered]
      %load_i = load i16, ptr %i, align [filtered]
      %0 = zext i16 %load_i to i64
      %tmpVar = getelementptr inbounds i32, ptr %deref, i64 %0
      %deref1 = load ptr, ptr %p, align [filtered]
      %tmpVar2 = getelementptr inbounds i32, ptr %deref1, i64 -1
      %load_tmpVar = load i32, ptr %tmpVar2, align [filtered]
      store i32 %load_tmpVar, ptr %tmpVar, align [filtered]
      ret void
    }
    "#);
}

#[test]
fn pointer_arithmetics_function_call() {
    // codegen should be successful for binary expression for pointer<->int / int<->pointer / pointer<->pointer
    let result = codegen(
        "
        FUNCTION foo : LINT
        END_FUNCTION

        PROGRAM main
        VAR
            pt : REF_TO INT;
            x : INT;
        END_VAR
        pt := REF(x);

        (* +/- *)
        pt := pt + foo();
        END_PROGRAM
        ",
    );
    filtered_assert_snapshot!(result);
}

#[test]
fn nested_call_statements() {
    // GIVEN some nested call statements
    let result = codegen(
        "
        FUNCTION foo : DINT
        VAR_INPUT
            a : DINT;
        END_VAR
        END_FUNCTION

        PROGRAM main
            foo(foo(2));
        END_PROGRAM
        ",
    );
    // WHEN compiled
    // WE expect a flat sequence of calls, no regions and branching
    filtered_assert_snapshot!(result);
}

#[test]
fn builtin_function_call_adr() {
    // GIVEN some nested call statements
    let result = codegen(
        "
        PROGRAM main
        VAR
            a : REF_TO DINT;
            b : DINT;
        END_VAR
            a := ADR(b);
            a := ADR(IN := b);
        END_PROGRAM
        ",
    );
    // WHEN compiled
    // We expect the same behaviour as if REF was called, due to the assignee being a pointer
    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { ptr, i32 }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      store ptr %b, ptr %a, align [filtered]
      store ptr %b, ptr %a, align [filtered]
      ret void
    }
    "#);
}

#[test]
fn builtin_function_call_ref() {
    // GIVEN some nested call statements
    let result = codegen(
        "
        PROGRAM main
        VAR
            a : REF_TO DINT;
            b : DINT;
        END_VAR
            a := REF(b);
            a := REF(IN := b);
        END_PROGRAM
        ",
    );
    // WHEN compiled
    // We expect a direct conversion and subsequent assignment to pointer(no call)
    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { ptr, i32 }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      store ptr %b, ptr %a, align [filtered]
      store ptr %b, ptr %a, align [filtered]
      ret void
    }
    "#);
}

#[test]
fn builtin_function_call_mux() {
    let result = codegen(
        "PROGRAM main
        VAR
            a,b,c,d,e : DINT;
        END_VAR
            a := MUX(3, b,c,d,e); // 3 = e
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn builtin_function_call_mux_with_aggregate_type() {
    let result = codegen(
        "PROGRAM main
        VAR
            str1 : STRING;
        END_VAR
            str1 := MUX(3, 'lorem', 'ipsum', 'dolor', 'sit'); // 3 = sit
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn builtin_function_call_sel() {
    let result = codegen(
        "PROGRAM main
        VAR
            a,b,c : DINT;
        END_VAR
            a := SEL(TRUE, b,c);
            a := SEL(G := TRUE, IN0 := b, IN1 := c);
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { i32, i32, i32 }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      %c = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 2
      %load_b = load i32, ptr %b, align [filtered]
      %load_c = load i32, ptr %c, align [filtered]
      %1 = select i1 true, i32 %load_c, i32 %load_b
      store i32 %1, ptr %a, align [filtered]
      %load_b1 = load i32, ptr %b, align [filtered]
      %load_c2 = load i32, ptr %c, align [filtered]
      %2 = select i1 true, i32 %load_c2, i32 %load_b1
      store i32 %2, ptr %a, align [filtered]
      ret void
    }
    "#);
}

#[test]
fn builtin_function_call_sel_as_expression() {
    let result = codegen(
        "PROGRAM main
        VAR
            a,b,c : DINT;
        END_VAR
            a := SEL(TRUE, b,c) + 10;
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn builtin_function_call_move() {
    let result = codegen(
        "PROGRAM main
        VAR
            a,b : DINT;
        END_VAR
            a := MOVE(b);
            a := MOVE(IN := b);
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { i32, i32 }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      %load_b = load i32, ptr %b, align [filtered]
      store i32 %load_b, ptr %a, align [filtered]
      %load_b1 = load i32, ptr %b, align [filtered]
      store i32 %load_b1, ptr %a, align [filtered]
      ret void
    }
    "#);
}

#[test]
fn builtin_function_call_abs_signed_ints() {
    let result = codegen(
        "PROGRAM main
        VAR
            a : SINT;
            b : INT;
            c : DINT;
            d : LINT;
        END_VAR
            a := ABS(a);
            b := ABS(b);
            c := ABS(c);
            d := ABS(IN := d);
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { i8, i16, i32, i64 }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      %c = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 2
      %d = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 3
      %load_a = load i8, ptr %a, align [filtered]
      %1 = call i8 @llvm.abs.i8(i8 %load_a, i1 false)
      store i8 %1, ptr %a, align [filtered]
      %load_b = load i16, ptr %b, align [filtered]
      %2 = call i16 @llvm.abs.i16(i16 %load_b, i1 false)
      store i16 %2, ptr %b, align [filtered]
      %load_c = load i32, ptr %c, align [filtered]
      %3 = call i32 @llvm.abs.i32(i32 %load_c, i1 false)
      store i32 %3, ptr %c, align [filtered]
      %load_d = load i64, ptr %d, align [filtered]
      %4 = call i64 @llvm.abs.i64(i64 %load_d, i1 false)
      store i64 %4, ptr %d, align [filtered]
      ret void
    }

    ; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
    declare i8 @llvm.abs.i8(i8, i1 immarg) #0

    ; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
    declare i16 @llvm.abs.i16(i16, i1 immarg) #0

    ; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
    declare i32 @llvm.abs.i32(i32, i1 immarg) #0

    ; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
    declare i64 @llvm.abs.i64(i64, i1 immarg) #0

    attributes #0 = { nocallback nofree nosync nounwind speculatable willreturn memory(none) }
    "#);
}

#[test]
fn builtin_function_call_abs_floats() {
    let result = codegen(
        "PROGRAM main
        VAR
            a : REAL;
            b : LREAL;
        END_VAR
            a := ABS(a);
            b := ABS(b);
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { float, double }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      %load_a = load float, ptr %a, align [filtered]
      %1 = call float @llvm.fabs.f32(float %load_a)
      store float %1, ptr %a, align [filtered]
      %load_b = load double, ptr %b, align [filtered]
      %2 = call double @llvm.fabs.f64(double %load_b)
      store double %2, ptr %b, align [filtered]
      ret void
    }

    ; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
    declare float @llvm.fabs.f32(float) #0

    ; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
    declare double @llvm.fabs.f64(double) #0

    attributes #0 = { nocallback nofree nosync nounwind speculatable willreturn memory(none) }
    "#);
}

#[test]
fn builtin_function_call_abs_unsigned_ints() {
    let result = codegen(
        "PROGRAM main
        VAR
            a : USINT;
            b : UINT;
            c : UDINT;
            d : ULINT;
        END_VAR
            a := ABS(a);
            b := ABS(b);
            c := ABS(c);
            d := ABS(d);
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { i8, i16, i32, i64 }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      %c = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 2
      %d = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 3
      %load_a = load i8, ptr %a, align [filtered]
      store i8 %load_a, ptr %a, align [filtered]
      %load_b = load i16, ptr %b, align [filtered]
      store i16 %load_b, ptr %b, align [filtered]
      %load_c = load i32, ptr %c, align [filtered]
      store i32 %load_c, ptr %c, align [filtered]
      %load_d = load i64, ptr %d, align [filtered]
      store i64 %load_d, ptr %d, align [filtered]
      ret void
    }
    "#);
}

#[test]
fn builtin_function_call_sizeof() {
    let result = codegen(
        "PROGRAM main
        VAR
            a: DINT;
            b: LINT;
        END_VAR
            a := SIZEOF(b);
            a := SIZEOF(IN := b);
        END_PROGRAM",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { i32, i64 }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      store i32 ptrtoint (ptr getelementptr (i64, ptr null, i32 1) to i32), ptr %a, align [filtered]
      store i32 ptrtoint (ptr getelementptr (i64, ptr null, i32 1) to i32), ptr %a, align [filtered]
      ret void
    }
    "#);
}

#[test]
fn builtin_function_call_lower_bound() {
    let result = codegen(
        "PROGRAM main
        VAR
            a: ARRAY[0..1] OF DINT;
            b: DINT;
        END_VAR
            b := foo(a);
        END_PROGRAM

        FUNCTION foo : DINT
        VAR_IN_OUT
            vla: ARRAY[*] OF DINT;
        END_VAR
            foo := LOWER_BOUND(vla, 1);
            foo := LOWER_BOUND(arr := vla, dim := 1);
        END_VAR
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { [2 x i32], i32 }
    %__foo_vla = type { ptr, [2 x i32] }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      %auto_deref = load [2 x i32], ptr %a, align [filtered]
      %outer_arr_gep = getelementptr inbounds [2 x i32], ptr %a, i32 0, i32 0
      %vla_struct = alloca %__foo_vla, align [filtered]
      %vla_array_gep = getelementptr inbounds nuw %__foo_vla, ptr %vla_struct, i32 0, i32 0
      %vla_dimensions_gep = getelementptr inbounds nuw %__foo_vla, ptr %vla_struct, i32 0, i32 1
      store [2 x i32] [i32 0, i32 1], ptr %vla_dimensions_gep, align [filtered]
      store ptr %outer_arr_gep, ptr %vla_array_gep, align [filtered]
      %1 = load %__foo_vla, ptr %vla_struct, align [filtered]
      %vla_struct_ptr = alloca %__foo_vla, align [filtered]
      store %__foo_vla %1, ptr %vla_struct_ptr, align [filtered]
      %call = call i32 @foo(ptr %vla_struct_ptr)
      store i32 %call, ptr %b, align [filtered]
      ret void
    }

    define i32 @foo(ptr %0) {
    entry:
      %foo = alloca i32, align [filtered]
      %vla = alloca ptr, align [filtered]
      store ptr %0, ptr %vla, align [filtered]
      store i32 0, ptr %foo, align [filtered]
      %deref = load ptr, ptr %vla, align [filtered]
      %dim = getelementptr inbounds nuw %__foo_vla, ptr %deref, i32 0, i32 1
      %1 = getelementptr inbounds [2 x i32], ptr %dim, i32 0, i32 0
      %2 = load i32, ptr %1, align [filtered]
      store i32 %2, ptr %foo, align [filtered]
      %deref1 = load ptr, ptr %vla, align [filtered]
      %dim2 = getelementptr inbounds nuw %__foo_vla, ptr %deref1, i32 0, i32 1
      %3 = getelementptr inbounds [2 x i32], ptr %dim2, i32 0, i32 0
      %4 = load i32, ptr %3, align [filtered]
      store i32 %4, ptr %foo, align [filtered]
      %foo_ret = load i32, ptr %foo, align [filtered]
      ret i32 %foo_ret
    }
    "#);
}

#[test]
fn builtin_function_call_upper_bound() {
    let result = codegen(
        "PROGRAM main
        VAR
            a: ARRAY[0..1] OF DINT;
            b: DINT;
        END_VAR
            b := foo(a);
        END_PROGRAM

        FUNCTION foo : DINT
        VAR_IN_OUT
            vla: ARRAY[*] OF DINT;
        END_VAR
            foo := UPPER_BOUND(vla, 1);
            foo := UPPER_BOUND(arr := vla, dim := 1);
        END_VAR
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { [2 x i32], i32 }
    %__foo_vla = type { ptr, [2 x i32] }

    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %a = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %b = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 1
      %auto_deref = load [2 x i32], ptr %a, align [filtered]
      %outer_arr_gep = getelementptr inbounds [2 x i32], ptr %a, i32 0, i32 0
      %vla_struct = alloca %__foo_vla, align [filtered]
      %vla_array_gep = getelementptr inbounds nuw %__foo_vla, ptr %vla_struct, i32 0, i32 0
      %vla_dimensions_gep = getelementptr inbounds nuw %__foo_vla, ptr %vla_struct, i32 0, i32 1
      store [2 x i32] [i32 0, i32 1], ptr %vla_dimensions_gep, align [filtered]
      store ptr %outer_arr_gep, ptr %vla_array_gep, align [filtered]
      %1 = load %__foo_vla, ptr %vla_struct, align [filtered]
      %vla_struct_ptr = alloca %__foo_vla, align [filtered]
      store %__foo_vla %1, ptr %vla_struct_ptr, align [filtered]
      %call = call i32 @foo(ptr %vla_struct_ptr)
      store i32 %call, ptr %b, align [filtered]
      ret void
    }

    define i32 @foo(ptr %0) {
    entry:
      %foo = alloca i32, align [filtered]
      %vla = alloca ptr, align [filtered]
      store ptr %0, ptr %vla, align [filtered]
      store i32 0, ptr %foo, align [filtered]
      %deref = load ptr, ptr %vla, align [filtered]
      %dim = getelementptr inbounds nuw %__foo_vla, ptr %deref, i32 0, i32 1
      %1 = getelementptr inbounds [2 x i32], ptr %dim, i32 0, i32 1
      %2 = load i32, ptr %1, align [filtered]
      store i32 %2, ptr %foo, align [filtered]
      %deref1 = load ptr, ptr %vla, align [filtered]
      %dim2 = getelementptr inbounds nuw %__foo_vla, ptr %deref1, i32 0, i32 1
      %3 = getelementptr inbounds [2 x i32], ptr %dim2, i32 0, i32 1
      %4 = load i32, ptr %3, align [filtered]
      store i32 %4, ptr %foo, align [filtered]
      %foo_ret = load i32, ptr %foo, align [filtered]
      ret i32 %foo_ret
    }
    "#);
}

#[test]
fn builtin_function_call_upper_bound_expr() {
    let result = codegen(
        "
        VAR_GLOBAL CONSTANT
            MY_CONST : DINT := 10;
        END_VAR
        PROGRAM main
        VAR
            a: ARRAY[0..1, 1..2, 2..3, 3..4] OF DINT;
            b: DINT;
        END_VAR
            b := foo(a);
        END_PROGRAM

        FUNCTION foo : DINT
        VAR_IN_OUT
            vla: ARRAY[*] OF DINT;
        END_VAR
            // upper bound of 4th dimension => 8th element in dimension array
            foo := UPPER_BOUND(vla, MY_CONST - (2 * 3));
            foo := UPPER_BOUND(arr := vla, dim := MY_CONST - (2 * 3));
        END_VAR
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn test_max_int() {
    let result = codegen(
        r"
    {external}
    FUNCTION MAX<U : ANY> : U
    VAR_INPUT in : {sized} U...; END_VAR
    END_FUNCTION

    FUNCTION main : INT
    main := MAX(INT#5,INT#2,INT#1,INT#3,INT#4,INT#7,INT#-1);
    END_FUNCTION",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn compare_date_time_literals() {
    let result = codegen(
        "
    PROGRAM main
    VAR_TEMP
        cmp1, cmp2, cmp3, cmp4, cmp5, cmp6, cmp7, cmp8 : BOOL;
    END_VAR
        cmp1 := TIME#2d4h6m8s10ms11us300ns < TIME#1d8h43m23s55ms;
        cmp2 := LTIME#2d4h6m8s10ms11us300ns > LTIME#1d8h43m23s55ms;

        cmp3 := TOD#23:59:59.999 < TOD#10:32:59;
        cmp4 := LTOD#23:59:59.999 > LTOD#10:32:59;

        cmp5 := DATE#2022-10-20 < DATE#1999-01-01;
        cmp6 := LDATE#2022-10-20 > LDATE#1999-01-01;

        cmp7 := DT#2022-10-20-23:59:59.999 < DT#1999-01-01-10:32;
        cmp8 := LDT#2022-10-20-23:59:59.999 > LDT#1999-01-01-10:32;
    END_PROGRAM
    ",
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn allowed_assignable_types() {
    let result = codegen(
        r#"
        PROGRAM main
        VAR
            v : INT;
            x : ARRAY[0..1] OF INT;
            y : REF_TO INT;
            z : REF_TO ARRAY[0..1] OF INT;
        END_VAR
            v := 0;
            x[0] := 1;
            y^ := 2;
            y^.1 := 3;
            z^[0] := 4;
            z^[1].1 := 5;
        END_PROGRAM
        "#,
    );

    filtered_assert_snapshot!(result);
}

#[test]
fn builtin_add_ints() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1, x2, x3 : DINT;
            l1 : LINT;
            s1 : SINT;
        END_VAR
            ADD(x1, x2, x3, l1, s1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_add_float() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1, x2, x3 : REAL;
            l1 : LREAL;
        END_VAR
            ADD(x1, x2, x3, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_add_mixed() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1, x2, x3 : REAL;
            l1 : LINT;
        END_VAR
            ADD(x1, x2, x3, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_mul_ints() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1, x2, x3 : DINT;
            l1 : LINT;
            s1 : SINT;
        END_VAR
            MUL(x1, x2, x3, l1, s1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_mul_float() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1, x2, x3 : REAL;
            l1 : LREAL;
        END_VAR
            MUL(x1, x2, x3, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_mul_mixed() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1, x2, x3 : REAL;
            l1 : LINT;
        END_VAR
            MUL(x1, x2, x3, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_sub_ints() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1 : DINT;
            l1 : LINT;
        END_VAR
            SUB(x1, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_sub_float() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1 : REAL;
            l1 : LREAL;
        END_VAR
            SUB(x1, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_sub_mixed() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1 : REAL;
            l1 : LINT;
        END_VAR
            SUB(x1, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_div_ints() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1 : DINT;
            l1 : LINT;
        END_VAR
            DIV(x1, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_div_float() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1 : REAL;
            l1 : LREAL;
        END_VAR
            DIV(x1, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_div_mixed() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x1 : REAL;
            l1 : LINT;
        END_VAR
            DIV(x1, l1);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res);
}

#[test]
fn builtin_div_with_named_arguments() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x : DINT := 20;
            y : DINT := 4;
        END_VAR
            DIV(IN1 := x, IN2 := y);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %x = alloca i32, align [filtered]
      %y = alloca i32, align [filtered]
      store i32 20, ptr %x, align [filtered]
      store i32 4, ptr %y, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_x = load i32, ptr %x, align [filtered]
      %load_y = load i32, ptr %y, align [filtered]
      %tmpVar = sdiv i32 %load_x, %load_y
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#);
}

#[test]
fn builtin_sub_with_named_arguments() {
    let src = r#"
        FUNCTION main : DINT
        VAR
            x : DINT := 20;
            y : DINT := 4;
        END_VAR
            SUB(IN1 := x, IN2 := y);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %x = alloca i32, align [filtered]
      %y = alloca i32, align [filtered]
      store i32 20, ptr %x, align [filtered]
      store i32 4, ptr %y, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_x = load i32, ptr %x, align [filtered]
      %load_y = load i32, ptr %y, align [filtered]
      %tmpVar = sub i32 %load_x, %load_y
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#);
}

#[test]
fn global_namespace_operator() {
    let src = r#"
    VAR_GLOBAL
        foo : DINT;
    END_VAR

    PROGRAM main
    VAR
        foo : DINT;
    END_VAR
        foo := .foo;
        foo := .foo + 1;
        foo := .foo + .foo;

        .foo := foo;
        .foo := .foo + 1;
    END_PROGRAM
    "#;

    let res = codegen(src);
    filtered_assert_snapshot!(res, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %main = type { i32 }

    @foo = global i32 0
    @main_instance = global %main zeroinitializer

    define void @main(ptr %0) {
    entry:
      %foo = getelementptr inbounds nuw %main, ptr %0, i32 0, i32 0
      %load_foo = load i32, ptr @foo, align [filtered]
      store i32 %load_foo, ptr %foo, align [filtered]
      %load_foo1 = load i32, ptr @foo, align [filtered]
      %tmpVar = add i32 %load_foo1, 1
      store i32 %tmpVar, ptr %foo, align [filtered]
      %load_foo2 = load i32, ptr @foo, align [filtered]
      %load_foo3 = load i32, ptr @foo, align [filtered]
      %tmpVar4 = add i32 %load_foo2, %load_foo3
      store i32 %tmpVar4, ptr %foo, align [filtered]
      %load_foo5 = load i32, ptr %foo, align [filtered]
      store i32 %load_foo5, ptr @foo, align [filtered]
      %load_foo6 = load i32, ptr @foo, align [filtered]
      %tmpVar7 = add i32 %load_foo6, 1
      store i32 %tmpVar7, ptr @foo, align [filtered]
      ret void
    }
    "#);
}

#[test]
fn unary_plus_expression_test() {
    let result = codegen(
        "
        PROGRAM exp
        VAR
            x : DINT;
        END_VAR
            +x;
            x := +x + 4;
            x := +-4 + 5;
            +-x;
            x := +foo(+x);
        END_PROGRAM

        FUNCTION foo : DINT
        VAR_INPUT
            x : DINT;
        END_VAR
            foo := +x;
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %exp = type { i32 }

    @exp_instance = global %exp zeroinitializer

    define void @exp(ptr %0) {
    entry:
      %x = getelementptr inbounds nuw %exp, ptr %0, i32 0, i32 0
      %load_x = load i32, ptr %x, align [filtered]
      %load_x1 = load i32, ptr %x, align [filtered]
      %tmpVar = add i32 %load_x1, 4
      store i32 %tmpVar, ptr %x, align [filtered]
      store i32 1, ptr %x, align [filtered]
      %load_x2 = load i32, ptr %x, align [filtered]
      %tmpVar3 = sub i32 0, %load_x2
      %load_x4 = load i32, ptr %x, align [filtered]
      %call = call i32 @foo(i32 %load_x4)
      store i32 %call, ptr %x, align [filtered]
      ret void
    }

    define i32 @foo(i32 %0) {
    entry:
      %foo = alloca i32, align [filtered]
      %x = alloca i32, align [filtered]
      store i32 %0, ptr %x, align [filtered]
      store i32 0, ptr %foo, align [filtered]
      %load_x = load i32, ptr %x, align [filtered]
      store i32 %load_x, ptr %foo, align [filtered]
      %foo_ret = load i32, ptr %foo, align [filtered]
      ret i32 %foo_ret
    }
    "#)
}

#[test]
fn division_of_signed_types_should_use_sdiv() {
    let result = codegen(
        "
        FUNCTION main : DINT
            VAR
                // SINT
                varSIntX: SINT := 4;
                varSIntY: SINT := 2;
                varSIntR: SINT := 0;

                // INT
                varIntX: INT := 9;
                varIntY: INT := 3;
                varIntR: INT := 0;

                // DINT
                varDIntX: DINT := 16;
                varDIntY: DINT := 4;
                varDIntR: DINT := 0;
            END_VAR

            varSIntR := varSIntX / varSIntY;
            varIntR := varIntX / varIntY;
            varDIntR := varDIntX / varDIntY;
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %varSIntX = alloca i8, align [filtered]
      %varSIntY = alloca i8, align [filtered]
      %varSIntR = alloca i8, align [filtered]
      %varIntX = alloca i16, align [filtered]
      %varIntY = alloca i16, align [filtered]
      %varIntR = alloca i16, align [filtered]
      %varDIntX = alloca i32, align [filtered]
      %varDIntY = alloca i32, align [filtered]
      %varDIntR = alloca i32, align [filtered]
      store i8 4, ptr %varSIntX, align [filtered]
      store i8 2, ptr %varSIntY, align [filtered]
      store i8 0, ptr %varSIntR, align [filtered]
      store i16 9, ptr %varIntX, align [filtered]
      store i16 3, ptr %varIntY, align [filtered]
      store i16 0, ptr %varIntR, align [filtered]
      store i32 16, ptr %varDIntX, align [filtered]
      store i32 4, ptr %varDIntY, align [filtered]
      store i32 0, ptr %varDIntR, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_varSIntX = load i8, ptr %varSIntX, align [filtered]
      %0 = sext i8 %load_varSIntX to i32
      %load_varSIntY = load i8, ptr %varSIntY, align [filtered]
      %1 = sext i8 %load_varSIntY to i32
      %tmpVar = sdiv i32 %0, %1
      %2 = trunc i32 %tmpVar to i8
      store i8 %2, ptr %varSIntR, align [filtered]
      %load_varIntX = load i16, ptr %varIntX, align [filtered]
      %3 = sext i16 %load_varIntX to i32
      %load_varIntY = load i16, ptr %varIntY, align [filtered]
      %4 = sext i16 %load_varIntY to i32
      %tmpVar1 = sdiv i32 %3, %4
      %5 = trunc i32 %tmpVar1 to i16
      store i16 %5, ptr %varIntR, align [filtered]
      %load_varDIntX = load i32, ptr %varDIntX, align [filtered]
      %load_varDIntY = load i32, ptr %varDIntY, align [filtered]
      %tmpVar2 = sdiv i32 %load_varDIntX, %load_varDIntY
      store i32 %tmpVar2, ptr %varDIntR, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#)
}

#[test]
fn division_of_unsigned_types_should_use_udiv() {
    let result = codegen(
        "
        FUNCTION main : DINT
            VAR
                // USINT
                varUSIntX: USINT := 4;
                varUSIntY: USINT := 2;
                varUSIntR: USINT := 0;

                // UINT
                varUIntX: UINT := 9;
                varUIntY: UINT := 3;
                varUIntR: UINT := 0;

                // UDINT
                varUDIntX: UDINT := 16;
                varUDIntY: UDINT := 4;
                varUDIntR: UDINT := 0;
            END_VAR

            varUSIntR := varUSIntX / varUSIntY;
            varUIntR := varUIntX / varUIntY;
            varUDIntR := varUDIntX / varUDIntY;
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %varUSIntX = alloca i8, align [filtered]
      %varUSIntY = alloca i8, align [filtered]
      %varUSIntR = alloca i8, align [filtered]
      %varUIntX = alloca i16, align [filtered]
      %varUIntY = alloca i16, align [filtered]
      %varUIntR = alloca i16, align [filtered]
      %varUDIntX = alloca i32, align [filtered]
      %varUDIntY = alloca i32, align [filtered]
      %varUDIntR = alloca i32, align [filtered]
      store i8 4, ptr %varUSIntX, align [filtered]
      store i8 2, ptr %varUSIntY, align [filtered]
      store i8 0, ptr %varUSIntR, align [filtered]
      store i16 9, ptr %varUIntX, align [filtered]
      store i16 3, ptr %varUIntY, align [filtered]
      store i16 0, ptr %varUIntR, align [filtered]
      store i32 16, ptr %varUDIntX, align [filtered]
      store i32 4, ptr %varUDIntY, align [filtered]
      store i32 0, ptr %varUDIntR, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_varUSIntX = load i8, ptr %varUSIntX, align [filtered]
      %0 = zext i8 %load_varUSIntX to i32
      %load_varUSIntY = load i8, ptr %varUSIntY, align [filtered]
      %1 = zext i8 %load_varUSIntY to i32
      %tmpVar = udiv i32 %0, %1
      %2 = trunc i32 %tmpVar to i8
      store i8 %2, ptr %varUSIntR, align [filtered]
      %load_varUIntX = load i16, ptr %varUIntX, align [filtered]
      %3 = zext i16 %load_varUIntX to i32
      %load_varUIntY = load i16, ptr %varUIntY, align [filtered]
      %4 = zext i16 %load_varUIntY to i32
      %tmpVar1 = udiv i32 %3, %4
      %5 = trunc i32 %tmpVar1 to i16
      store i16 %5, ptr %varUIntR, align [filtered]
      %load_varUDIntX = load i32, ptr %varUDIntX, align [filtered]
      %load_varUDIntY = load i32, ptr %varUDIntY, align [filtered]
      %tmpVar2 = udiv i32 %load_varUDIntX, %load_varUDIntY
      store i32 %tmpVar2, ptr %varUDIntR, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#)
}

#[test]
fn division_of_mix_signed_types_should_use_sdiv() {
    let result = codegen(
        "
        FUNCTION main : DINT
            VAR
                // USINT
                varUSIntX: USINT := 4;
                varSIntY: SINT := 2;
                varSIntR: SINT := 0;

                // UINT
                varUIntX: UINT := 9;
                varIntY: INT := 3;
                varIntR: INT := 0;

                // UDINT
                varUDIntX: UDINT := 16;
                varDIntY: DINT := 4;
                varDIntR: DINT := 0;
            END_VAR

            varSIntR := varUSIntX / varSIntY;
            varIntR := varUIntX / varIntY;
            varDIntR := varUDIntX / varDIntY;
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %varUSIntX = alloca i8, align [filtered]
      %varSIntY = alloca i8, align [filtered]
      %varSIntR = alloca i8, align [filtered]
      %varUIntX = alloca i16, align [filtered]
      %varIntY = alloca i16, align [filtered]
      %varIntR = alloca i16, align [filtered]
      %varUDIntX = alloca i32, align [filtered]
      %varDIntY = alloca i32, align [filtered]
      %varDIntR = alloca i32, align [filtered]
      store i8 4, ptr %varUSIntX, align [filtered]
      store i8 2, ptr %varSIntY, align [filtered]
      store i8 0, ptr %varSIntR, align [filtered]
      store i16 9, ptr %varUIntX, align [filtered]
      store i16 3, ptr %varIntY, align [filtered]
      store i16 0, ptr %varIntR, align [filtered]
      store i32 16, ptr %varUDIntX, align [filtered]
      store i32 4, ptr %varDIntY, align [filtered]
      store i32 0, ptr %varDIntR, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_varUSIntX = load i8, ptr %varUSIntX, align [filtered]
      %0 = zext i8 %load_varUSIntX to i32
      %load_varSIntY = load i8, ptr %varSIntY, align [filtered]
      %1 = sext i8 %load_varSIntY to i32
      %tmpVar = sdiv i32 %0, %1
      %2 = trunc i32 %tmpVar to i8
      store i8 %2, ptr %varSIntR, align [filtered]
      %load_varUIntX = load i16, ptr %varUIntX, align [filtered]
      %3 = zext i16 %load_varUIntX to i32
      %load_varIntY = load i16, ptr %varIntY, align [filtered]
      %4 = sext i16 %load_varIntY to i32
      %tmpVar1 = sdiv i32 %3, %4
      %5 = trunc i32 %tmpVar1 to i16
      store i16 %5, ptr %varIntR, align [filtered]
      %load_varUDIntX = load i32, ptr %varUDIntX, align [filtered]
      %load_varDIntY = load i32, ptr %varDIntY, align [filtered]
      %tmpVar2 = sdiv i32 %load_varUDIntX, %load_varDIntY
      store i32 %tmpVar2, ptr %varDIntR, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#)
}

#[test]
fn modulo_of_signed_types_should_use_srem() {
    let result = codegen(
        "
        FUNCTION main : DINT
            VAR
                // SINT
                varSIntX: SINT := 4;
                varSIntY: SINT := 2;
                varSIntR: SINT := 0;

                // INT
                varIntX: INT := 9;
                varIntY: INT := 3;
                varIntR: INT := 0;

                // DINT
                varDIntX: DINT := 16;
                varDIntY: DINT := 4;
                varDIntR: DINT := 0;
            END_VAR

            varSIntR := varSIntX MOD varSIntY;
            varIntR := varIntX MOD varIntY;
            varDIntR := varDIntX MOD varDIntY;
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %varSIntX = alloca i8, align [filtered]
      %varSIntY = alloca i8, align [filtered]
      %varSIntR = alloca i8, align [filtered]
      %varIntX = alloca i16, align [filtered]
      %varIntY = alloca i16, align [filtered]
      %varIntR = alloca i16, align [filtered]
      %varDIntX = alloca i32, align [filtered]
      %varDIntY = alloca i32, align [filtered]
      %varDIntR = alloca i32, align [filtered]
      store i8 4, ptr %varSIntX, align [filtered]
      store i8 2, ptr %varSIntY, align [filtered]
      store i8 0, ptr %varSIntR, align [filtered]
      store i16 9, ptr %varIntX, align [filtered]
      store i16 3, ptr %varIntY, align [filtered]
      store i16 0, ptr %varIntR, align [filtered]
      store i32 16, ptr %varDIntX, align [filtered]
      store i32 4, ptr %varDIntY, align [filtered]
      store i32 0, ptr %varDIntR, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_varSIntX = load i8, ptr %varSIntX, align [filtered]
      %0 = sext i8 %load_varSIntX to i32
      %load_varSIntY = load i8, ptr %varSIntY, align [filtered]
      %1 = sext i8 %load_varSIntY to i32
      %tmpVar = srem i32 %0, %1
      %2 = trunc i32 %tmpVar to i8
      store i8 %2, ptr %varSIntR, align [filtered]
      %load_varIntX = load i16, ptr %varIntX, align [filtered]
      %3 = sext i16 %load_varIntX to i32
      %load_varIntY = load i16, ptr %varIntY, align [filtered]
      %4 = sext i16 %load_varIntY to i32
      %tmpVar1 = srem i32 %3, %4
      %5 = trunc i32 %tmpVar1 to i16
      store i16 %5, ptr %varIntR, align [filtered]
      %load_varDIntX = load i32, ptr %varDIntX, align [filtered]
      %load_varDIntY = load i32, ptr %varDIntY, align [filtered]
      %tmpVar2 = srem i32 %load_varDIntX, %load_varDIntY
      store i32 %tmpVar2, ptr %varDIntR, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#)
}

#[test]
fn modulo_of_unsigned_types_should_use_urem() {
    let result = codegen(
        "
        FUNCTION main : DINT
            VAR
                // USINT
                varUSIntX: USINT := 4;
                varUSIntY: USINT := 2;
                varUSIntR: USINT := 0;

                // UINT
                varUIntX: UINT := 9;
                varUIntY: UINT := 3;
                varUIntR: UINT := 0;

                // UDINT
                varUDIntX: UDINT := 16;
                varUDIntY: UDINT := 4;
                varUDIntR: UDINT := 0;
            END_VAR

            varUSIntR := varUSIntX MOD varUSIntY;
            varUIntR := varUIntX MOD varUIntY;
            varUDIntR := varUDIntX MOD varUDIntY;
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %varUSIntX = alloca i8, align [filtered]
      %varUSIntY = alloca i8, align [filtered]
      %varUSIntR = alloca i8, align [filtered]
      %varUIntX = alloca i16, align [filtered]
      %varUIntY = alloca i16, align [filtered]
      %varUIntR = alloca i16, align [filtered]
      %varUDIntX = alloca i32, align [filtered]
      %varUDIntY = alloca i32, align [filtered]
      %varUDIntR = alloca i32, align [filtered]
      store i8 4, ptr %varUSIntX, align [filtered]
      store i8 2, ptr %varUSIntY, align [filtered]
      store i8 0, ptr %varUSIntR, align [filtered]
      store i16 9, ptr %varUIntX, align [filtered]
      store i16 3, ptr %varUIntY, align [filtered]
      store i16 0, ptr %varUIntR, align [filtered]
      store i32 16, ptr %varUDIntX, align [filtered]
      store i32 4, ptr %varUDIntY, align [filtered]
      store i32 0, ptr %varUDIntR, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_varUSIntX = load i8, ptr %varUSIntX, align [filtered]
      %0 = zext i8 %load_varUSIntX to i32
      %load_varUSIntY = load i8, ptr %varUSIntY, align [filtered]
      %1 = zext i8 %load_varUSIntY to i32
      %tmpVar = urem i32 %0, %1
      %2 = trunc i32 %tmpVar to i8
      store i8 %2, ptr %varUSIntR, align [filtered]
      %load_varUIntX = load i16, ptr %varUIntX, align [filtered]
      %3 = zext i16 %load_varUIntX to i32
      %load_varUIntY = load i16, ptr %varUIntY, align [filtered]
      %4 = zext i16 %load_varUIntY to i32
      %tmpVar1 = urem i32 %3, %4
      %5 = trunc i32 %tmpVar1 to i16
      store i16 %5, ptr %varUIntR, align [filtered]
      %load_varUDIntX = load i32, ptr %varUDIntX, align [filtered]
      %load_varUDIntY = load i32, ptr %varUDIntY, align [filtered]
      %tmpVar2 = urem i32 %load_varUDIntX, %load_varUDIntY
      store i32 %tmpVar2, ptr %varUDIntR, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#)
}

#[test]
fn modulo_of_mix_signed_types_should_use_srem() {
    let result = codegen(
        "
        FUNCTION main : DINT
            VAR
                // USINT
                varUSIntX: USINT := 4;
                varSIntY: SINT := 2;
                varSIntR: SINT := 0;

                // UINT
                varUIntX: UINT := 9;
                varIntY: INT := 3;
                varIntR: INT := 0;

                // UDINT
                varUDIntX: UDINT := 16;
                varDIntY: DINT := 4;
                varDIntR: DINT := 0;
            END_VAR

            varSIntR := varUSIntX MOD varSIntY;
            varIntR := varUIntX MOD varIntY;
            varDIntR := varUDIntX MOD varDIntY;
        END_FUNCTION
    ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %varUSIntX = alloca i8, align [filtered]
      %varSIntY = alloca i8, align [filtered]
      %varSIntR = alloca i8, align [filtered]
      %varUIntX = alloca i16, align [filtered]
      %varIntY = alloca i16, align [filtered]
      %varIntR = alloca i16, align [filtered]
      %varUDIntX = alloca i32, align [filtered]
      %varDIntY = alloca i32, align [filtered]
      %varDIntR = alloca i32, align [filtered]
      store i8 4, ptr %varUSIntX, align [filtered]
      store i8 2, ptr %varSIntY, align [filtered]
      store i8 0, ptr %varSIntR, align [filtered]
      store i16 9, ptr %varUIntX, align [filtered]
      store i16 3, ptr %varIntY, align [filtered]
      store i16 0, ptr %varIntR, align [filtered]
      store i32 16, ptr %varUDIntX, align [filtered]
      store i32 4, ptr %varDIntY, align [filtered]
      store i32 0, ptr %varDIntR, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_varUSIntX = load i8, ptr %varUSIntX, align [filtered]
      %0 = zext i8 %load_varUSIntX to i32
      %load_varSIntY = load i8, ptr %varSIntY, align [filtered]
      %1 = sext i8 %load_varSIntY to i32
      %tmpVar = srem i32 %0, %1
      %2 = trunc i32 %tmpVar to i8
      store i8 %2, ptr %varSIntR, align [filtered]
      %load_varUIntX = load i16, ptr %varUIntX, align [filtered]
      %3 = zext i16 %load_varUIntX to i32
      %load_varIntY = load i16, ptr %varIntY, align [filtered]
      %4 = sext i16 %load_varIntY to i32
      %tmpVar1 = srem i32 %3, %4
      %5 = trunc i32 %tmpVar1 to i16
      store i16 %5, ptr %varIntR, align [filtered]
      %load_varUDIntX = load i32, ptr %varUDIntX, align [filtered]
      %load_varDIntY = load i32, ptr %varDIntY, align [filtered]
      %tmpVar2 = srem i32 %load_varUDIntX, %load_varDIntY
      store i32 %tmpVar2, ptr %varDIntR, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#)
}

#[test]
fn date_time_operators_call_the_standard_functions() {
    let src = r#"
        {external} FUNCTION ADD_DT_TIME : DT VAR_INPUT IN1 : DT; IN2 : TIME; END_VAR END_FUNCTION
        {external} FUNCTION SUB_TIME : TIME VAR_INPUT IN1 : TIME; IN2 : TIME; END_VAR END_FUNCTION
        {external} FUNCTION MUL_TIME__LINT : TIME VAR_INPUT IN1 : TIME; IN2 : LINT; END_VAR END_FUNCTION

        FUNCTION main : DINT
        VAR
            dt : DT;
            t1, t2 : TIME;
            n : LINT;
        END_VAR
            dt := dt + t1;
            t1 := t1 - t2;
            t1 := t1 * 2;
            t1 := 2 * t1;
            t1 := t1 + n;
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    declare i32 @ADD_DT_TIME(i32, i32)

    declare i32 @SUB_TIME(i32, i32)

    declare i32 @MUL_TIME__LINT(i32, i64)

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %dt = alloca i32, align [filtered]
      %t1 = alloca i32, align [filtered]
      %t2 = alloca i32, align [filtered]
      %n = alloca i64, align [filtered]
      store i32 0, ptr %dt, align [filtered]
      store i32 0, ptr %t1, align [filtered]
      store i32 0, ptr %t2, align [filtered]
      store i64 0, ptr %n, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_dt = load i32, ptr %dt, align [filtered]
      %load_t1 = load i32, ptr %t1, align [filtered]
      %call = call i32 @ADD_DT_TIME(i32 %load_dt, i32 %load_t1)
      store i32 %call, ptr %dt, align [filtered]
      %load_t11 = load i32, ptr %t1, align [filtered]
      %load_t2 = load i32, ptr %t2, align [filtered]
      %call2 = call i32 @SUB_TIME(i32 %load_t11, i32 %load_t2)
      store i32 %call2, ptr %t1, align [filtered]
      %load_t13 = load i32, ptr %t1, align [filtered]
      %call4 = call i32 @MUL_TIME__LINT(i32 %load_t13, i64 2)
      store i32 %call4, ptr %t1, align [filtered]
      %load_t15 = load i32, ptr %t1, align [filtered]
      %call6 = call i32 @MUL_TIME__LINT(i32 %load_t15, i64 2)
      store i32 %call6, ptr %t1, align [filtered]
      %load_t17 = load i32, ptr %t1, align [filtered]
      %load_n = load i64, ptr %n, align [filtered]
      %0 = trunc i64 %load_n to i32
      %tmpVar = add i32 %load_t17, %0
      store i32 %tmpVar, ptr %t1, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#);
}

#[test]
fn builtin_arithmetic_with_date_and_time_arguments_calls_the_standard_functions() {
    let src = r#"
        {external} FUNCTION ADD_DT_TIME : DT VAR_INPUT IN1 : DT; IN2 : TIME; END_VAR END_FUNCTION
        {external} FUNCTION SUB_DT_DT : TIME VAR_INPUT IN1 : DT; IN2 : DT; END_VAR END_FUNCTION
        {external} FUNCTION MUL_TIME__LINT : TIME VAR_INPUT IN1 : TIME; IN2 : LINT; END_VAR END_FUNCTION

        FUNCTION main : DINT
        VAR
            dt1, dt2 : DT;
            t : TIME;
        END_VAR
            dt1 := ADD(dt1, t, t);
            t := SUB(dt1, dt2);
            t := MUL(2, t, 3);
            t := ADD(t, 5);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    declare i32 @ADD_DT_TIME(i32, i32)

    declare i32 @SUB_DT_DT(i32, i32)

    declare i32 @MUL_TIME__LINT(i32, i64)

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %dt1 = alloca i32, align [filtered]
      %dt2 = alloca i32, align [filtered]
      %t = alloca i32, align [filtered]
      store i32 0, ptr %dt1, align [filtered]
      store i32 0, ptr %dt2, align [filtered]
      store i32 0, ptr %t, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_dt1 = load i32, ptr %dt1, align [filtered]
      %load_t = load i32, ptr %t, align [filtered]
      %call = call i32 @ADD_DT_TIME(i32 %load_dt1, i32 %load_t)
      %load_t1 = load i32, ptr %t, align [filtered]
      %call2 = call i32 @ADD_DT_TIME(i32 %call, i32 %load_t1)
      store i32 %call2, ptr %dt1, align [filtered]
      %load_dt13 = load i32, ptr %dt1, align [filtered]
      %load_dt2 = load i32, ptr %dt2, align [filtered]
      %call4 = call i32 @SUB_DT_DT(i32 %load_dt13, i32 %load_dt2)
      store i32 %call4, ptr %t, align [filtered]
      %load_t5 = load i32, ptr %t, align [filtered]
      %call6 = call i32 @MUL_TIME__LINT(i32 %load_t5, i64 2)
      %call7 = call i32 @MUL_TIME__LINT(i32 %call6, i64 3)
      store i32 %call7, ptr %t, align [filtered]
      %load_t8 = load i32, ptr %t, align [filtered]
      %tmpVar = add i32 %load_t8, 5
      store i32 %tmpVar, ptr %t, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#);
}

#[test]
fn replaced_expressions_are_cast_to_the_expected_type() {
    let src = r#"
        {external} FUNCTION MUL_TIME__REAL : TIME VAR_INPUT IN1 : TIME; IN2 : REAL; END_VAR END_FUNCTION
        {external} FUNCTION ADD_TOD_TIME : TOD VAR_INPUT IN1 : TOD; IN2 : TIME; END_VAR END_FUNCTION

        FUNCTION main : DINT
        VAR
            t : TIME;
            tod : TOD;
            n : DINT;
            r : REAL;
            x : LREAL;
        END_VAR
            x := t * r;
            x := ADD(n, n);
            n := ADD(n, r);
            tod := (tod + t);
        END_FUNCTION
    "#;

    let res = codegen(src);

    filtered_assert_snapshot!(res, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    declare i32 @MUL_TIME__REAL(i32, float)

    declare i32 @ADD_TOD_TIME(i32, i32)

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %t = alloca i32, align [filtered]
      %tod = alloca i32, align [filtered]
      %n = alloca i32, align [filtered]
      %r = alloca float, align [filtered]
      %x = alloca double, align [filtered]
      store i32 0, ptr %t, align [filtered]
      store i32 0, ptr %tod, align [filtered]
      store i32 0, ptr %n, align [filtered]
      store float 0.000000e+00, ptr %r, align [filtered]
      store double 0.000000e+00, ptr %x, align [filtered]
      store i32 0, ptr %main, align [filtered]
      %load_t = load i32, ptr %t, align [filtered]
      %load_r = load float, ptr %r, align [filtered]
      %call = call i32 @MUL_TIME__REAL(i32 %load_t, float %load_r)
      %0 = uitofp i32 %call to double
      store double %0, ptr %x, align [filtered]
      %load_n = load i32, ptr %n, align [filtered]
      %load_n1 = load i32, ptr %n, align [filtered]
      %tmpVar = add i32 %load_n, %load_n1
      %1 = sitofp i32 %tmpVar to double
      store double %1, ptr %x, align [filtered]
      %load_n2 = load i32, ptr %n, align [filtered]
      %2 = sitofp i32 %load_n2 to float
      %load_r3 = load float, ptr %r, align [filtered]
      %tmpVar4 = fadd float %2, %load_r3
      %3 = fptosi float %tmpVar4 to i32
      store i32 %3, ptr %n, align [filtered]
      %load_tod = load i32, ptr %tod, align [filtered]
      %load_t5 = load i32, ptr %t, align [filtered]
      %call6 = call i32 @ADD_TOD_TIME(i32 %load_tod, i32 %load_t5)
      store i32 %call6, ptr %tod, align [filtered]
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }
    "#);
}

#[test]
fn isvalidref_compares_the_reference_with_null() {
    let result = codegen(
        r#"
        FUNCTION main : BOOL
        VAR
            r : REFERENCE TO INT;
        END_VAR
            main := __ISVALIDREF(r);
        END_FUNCTION
        "#,
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define i8 @main() {
    entry:
      %main = alloca i8, align [filtered]
      %r = alloca ptr, align [filtered]
      store ptr null, ptr %r, align [filtered]
      store i8 0, ptr %main, align [filtered]
      %deref = load ptr, ptr %r, align [filtered]
      %is_valid_ref = icmp ne ptr %deref, null
      %0 = zext i1 %is_valid_ref to i8
      store i8 %0, ptr %main, align [filtered]
      %main_ret = load i8, ptr %main, align [filtered]
      ret i8 %main_ret
    }
    "#);
}
