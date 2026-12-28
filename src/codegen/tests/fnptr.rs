use crate::codegen::test_utils::codegen;
use plc_util::filtered_assert_snapshot;

#[test]
fn function_pointer_method_no_parameters() {
    let result = codegen(
        r"
        FUNCTION_BLOCK A
            METHOD foo
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                instanceA: A;
                fooPtr: __FPOINTER A.foo := ADR(A.foo);
            END_VAR

            fooPtr^(instanceA);
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %A = type {}

    define void @A(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      ret void
    }

    define void @A__foo(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      ret void
    }

    define void @main() {
    entry:
      %instanceA = alloca %A, align [filtered]
      %fooPtr = alloca ptr, align [filtered]
      call void @llvm.memset.p0.i64(ptr align [filtered] %instanceA, i8 0, i64 ptrtoint (ptr getelementptr (%A, ptr null, i32 1) to i64), i1 false)
      store ptr @A__foo, ptr %fooPtr, align [filtered]
      %0 = load ptr, ptr %fooPtr, align [filtered]
      call void %0(ptr %instanceA)
      ret void
    }

    ; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: write)
    declare void @llvm.memset.p0.i64(ptr writeonly captures(none), i8, i64, i1 immarg) #0

    attributes #0 = { nocallback nofree nounwind willreturn memory(argmem: write) }
    "#);
}

#[test]
fn function_pointer_method_with_return_type() {
    let result = codegen(
        r"
        FUNCTION_BLOCK A
            METHOD foo: DINT
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                instanceA: A;
                fooPtr: __FPOINTER A.foo := ADR(A.foo);
            END_VAR

            fooPtr^(instanceA);
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %A = type {}

    define void @A(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      ret void
    }

    define i32 @A__foo(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      %A.foo = alloca i32, align [filtered]
      store i32 0, ptr %A.foo, align [filtered]
      %A__foo_ret = load i32, ptr %A.foo, align [filtered]
      ret i32 %A__foo_ret
    }

    define void @main() {
    entry:
      %instanceA = alloca %A, align [filtered]
      %fooPtr = alloca ptr, align [filtered]
      call void @llvm.memset.p0.i64(ptr align [filtered] %instanceA, i8 0, i64 ptrtoint (ptr getelementptr (%A, ptr null, i32 1) to i64), i1 false)
      store ptr @A__foo, ptr %fooPtr, align [filtered]
      %0 = load ptr, ptr %fooPtr, align [filtered]
      %fnptr_call = call i32 %0(ptr %instanceA)
      ret void
    }

    ; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: write)
    declare void @llvm.memset.p0.i64(ptr writeonly captures(none), i8, i64, i1 immarg) #0

    attributes #0 = { nocallback nofree nounwind willreturn memory(argmem: write) }
    "#);
}

#[test]
fn function_pointer_method_with_return_type_aggregate() {
    let result = codegen(
        r"
        FUNCTION_BLOCK A
            METHOD foo: STRING
              foo := 'aaaaa';
            END_METHOD

            METHOD bar: ARRAY[1..5] OF DINT
              bar := [1, 2, 3, 4, 5];
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                instanceA: A;
                fooPtr: __FPOINTER A.foo := ADR(A.foo);
                barPtr: __FPOINTER A.bar := ADR(A.bar);
            END_VAR

            fooPtr^(instanceA);
            barPtr^(instanceA);
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %A = type {}

    @utf08_literal_0 = private unnamed_addr constant [6 x i8] c"aaaaa\00"
    @.const_init = private unnamed_addr constant [5 x i32] [i32 1, i32 2, i32 3, i32 4, i32 5]

    define void @A(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      ret void
    }

    define void @A__foo(ptr %0, ptr %1) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      %foo = alloca ptr, align [filtered]
      store ptr %1, ptr %foo, align [filtered]
      %deref = load ptr, ptr %foo, align [filtered]
      call void @llvm.memcpy.p0.p0.i32(ptr align [filtered] %deref, ptr align [filtered] @utf08_literal_0, i32 6, i1 false)
      ret void
    }

    define void @A__bar(ptr %0, ptr %1) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      %bar = alloca ptr, align [filtered]
      store ptr %1, ptr %bar, align [filtered]
      %deref = load ptr, ptr %bar, align [filtered]
      call void @llvm.memcpy.p0.p0.i64(ptr align [filtered] %deref, ptr align [filtered] @.const_init, i64 ptrtoint (ptr getelementptr ([5 x i32], ptr null, i32 1) to i64), i1 false)
      ret void
    }

    define void @main() {
    entry:
      %instanceA = alloca %A, align [filtered]
      %fooPtr = alloca ptr, align [filtered]
      %barPtr = alloca ptr, align [filtered]
      call void @llvm.memset.p0.i64(ptr align [filtered] %instanceA, i8 0, i64 ptrtoint (ptr getelementptr (%A, ptr null, i32 1) to i64), i1 false)
      store ptr @A__foo, ptr %fooPtr, align [filtered]
      store ptr @A__bar, ptr %barPtr, align [filtered]
      %__0 = alloca [81 x i8], align [filtered]
      call void @llvm.lifetime.start.p0(i64 -1, ptr %__0)
      call void @llvm.memset.p0.i64(ptr align [filtered] %__0, i8 0, i64 ptrtoint (ptr getelementptr ([81 x i8], ptr null, i32 1) to i64), i1 false)
      %0 = load ptr, ptr %fooPtr, align [filtered]
      call void %0(ptr %instanceA, ptr %__0)
      %load___0 = load [81 x i8], ptr %__0, align [filtered]
      call void @llvm.lifetime.end.p0(i64 -1, ptr %__0)
      %__1 = alloca [5 x i32], align [filtered]
      call void @llvm.lifetime.start.p0(i64 -1, ptr %__1)
      call void @llvm.memset.p0.i64(ptr align [filtered] %__1, i8 0, i64 ptrtoint (ptr getelementptr ([5 x i32], ptr null, i32 1) to i64), i1 false)
      %1 = load ptr, ptr %barPtr, align [filtered]
      call void %1(ptr %instanceA, ptr %__1)
      %load___1 = load [5 x i32], ptr %__1, align [filtered]
      call void @llvm.lifetime.end.p0(i64 -1, ptr %__1)
      ret void
    }

    ; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: readwrite)
    declare void @llvm.memcpy.p0.p0.i32(ptr noalias writeonly captures(none), ptr noalias readonly captures(none), i32, i1 immarg) #0

    ; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: readwrite)
    declare void @llvm.memcpy.p0.p0.i64(ptr noalias writeonly captures(none), ptr noalias readonly captures(none), i64, i1 immarg) #0

    ; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: write)
    declare void @llvm.memset.p0.i64(ptr writeonly captures(none), i8, i64, i1 immarg) #1

    ; Function Attrs: nocallback nofree nosync nounwind willreturn memory(argmem: readwrite)
    declare void @llvm.lifetime.start.p0(i64 immarg, ptr captures(none)) #2

    ; Function Attrs: nocallback nofree nosync nounwind willreturn memory(argmem: readwrite)
    declare void @llvm.lifetime.end.p0(i64 immarg, ptr captures(none)) #2

    attributes #0 = { nocallback nofree nounwind willreturn memory(argmem: readwrite) }
    attributes #1 = { nocallback nofree nounwind willreturn memory(argmem: write) }
    attributes #2 = { nocallback nofree nosync nounwind willreturn memory(argmem: readwrite) }
    "#);
}

#[test]
fn function_pointer_method_with_all_variable_parameter_types() {
    let result = codegen(
        r"
        FUNCTION_BLOCK A
            METHOD foo: DINT
              VAR_INPUT
                in: DINT;
              END_VAR

              VAR_OUTPUT
                out: STRING;
              END_VAR

              VAR_IN_OUT
                inout: ARRAY[1..5] OF DINT;
              END_VAR

            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                instanceA: A;
                fooPtr: __FPOINTER A.foo := ADR(A.foo);
                localIn: DINT;
                localOut: STRING;
                localInOut: ARRAY[1..5] OF DINT;
            END_VAR

            // fooPtr^(instanceA, localIn, localOut, localInOut);
            fooPtr^(instanceA, out => localOut, inout := localInOut, in := localIn); // Arguments shifted by one to the right
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %A = type {}

    define void @A(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      ret void
    }

    define i32 @A__foo(ptr %0, i32 %1, ptr %2, ptr %3) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      %A.foo = alloca i32, align [filtered]
      %in = alloca i32, align [filtered]
      store i32 %1, ptr %in, align [filtered]
      %out = alloca ptr, align [filtered]
      store ptr %2, ptr %out, align [filtered]
      %inout = alloca ptr, align [filtered]
      store ptr %3, ptr %inout, align [filtered]
      store i32 0, ptr %A.foo, align [filtered]
      %4 = load ptr, ptr %out, align [filtered]
      call void @llvm.memset.p0.i64(ptr align [filtered] %4, i8 0, i64 ptrtoint (ptr getelementptr ([81 x i8], ptr null, i32 1) to i64), i1 false)
      %A__foo_ret = load i32, ptr %A.foo, align [filtered]
      ret i32 %A__foo_ret
    }

    define void @main() {
    entry:
      %instanceA = alloca %A, align [filtered]
      %fooPtr = alloca ptr, align [filtered]
      %localIn = alloca i32, align [filtered]
      %localOut = alloca [81 x i8], align [filtered]
      %localInOut = alloca [5 x i32], align [filtered]
      call void @llvm.memset.p0.i64(ptr align [filtered] %instanceA, i8 0, i64 ptrtoint (ptr getelementptr (%A, ptr null, i32 1) to i64), i1 false)
      store ptr @A__foo, ptr %fooPtr, align [filtered]
      store i32 0, ptr %localIn, align [filtered]
      call void @llvm.memset.p0.i64(ptr align [filtered] %localOut, i8 0, i64 ptrtoint (ptr getelementptr ([81 x i8], ptr null, i32 1) to i64), i1 false)
      call void @llvm.memset.p0.i64(ptr align [filtered] %localInOut, i8 0, i64 ptrtoint (ptr getelementptr ([5 x i32], ptr null, i32 1) to i64), i1 false)
      %0 = load ptr, ptr %fooPtr, align [filtered]
      %load_localIn = load i32, ptr %localIn, align [filtered]
      %fnptr_call = call i32 %0(ptr %instanceA, i32 %load_localIn, ptr %localOut, ptr %localInOut)
      ret void
    }

    ; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: write)
    declare void @llvm.memset.p0.i64(ptr writeonly captures(none), i8, i64, i1 immarg) #0

    attributes #0 = { nocallback nofree nounwind willreturn memory(argmem: write) }
    "#);
}

#[test]
fn function_block_body() {
    let result = codegen(
        r"
        FUNCTION_BLOCK A
            VAR
                local: DINT;
            END_VAR

            VAR_INPUT
                in: INT;
            END_VAR

            VAR_OUTPUT
                out: DINT;
            END_VAR

            VAR_IN_OUT
                inout: LINT;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                instanceA: A;
                bodyPtr: __FPOINTER A := ADR(A);

                localIn: INT;
                localOut: DINT;
                localInout: LINT;
            END_VAR

            bodyPtr^(instanceA, localIn, localOut, localInout);
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %A = type { i32, i16, i32, ptr }

    define void @A(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      %local = getelementptr inbounds nuw %A, ptr %0, i32 0, i32 0
      %in = getelementptr inbounds nuw %A, ptr %0, i32 0, i32 1
      %out = getelementptr inbounds nuw %A, ptr %0, i32 0, i32 2
      %inout = getelementptr inbounds nuw %A, ptr %0, i32 0, i32 3
      ret void
    }

    define void @main() {
    entry:
      %instanceA = alloca %A, align [filtered]
      %bodyPtr = alloca ptr, align [filtered]
      %localIn = alloca i16, align [filtered]
      %localOut = alloca i32, align [filtered]
      %localInout = alloca i64, align [filtered]
      call void @llvm.memset.p0.i64(ptr align [filtered] %instanceA, i8 0, i64 ptrtoint (ptr getelementptr (%A, ptr null, i32 1) to i64), i1 false)
      store ptr @A, ptr %bodyPtr, align [filtered]
      store i16 0, ptr %localIn, align [filtered]
      store i32 0, ptr %localOut, align [filtered]
      store i64 0, ptr %localInout, align [filtered]
      %0 = load ptr, ptr %bodyPtr, align [filtered]
      %1 = getelementptr inbounds %A, ptr %instanceA, i32 0, i32 1
      %load_localIn = load i16, ptr %localIn, align [filtered]
      store i16 %load_localIn, ptr %1, align [filtered]
      %2 = getelementptr inbounds %A, ptr %instanceA, i32 0, i32 3
      store ptr %localInout, ptr %2, align [filtered]
      call void %0(ptr %instanceA)
      %3 = getelementptr inbounds %A, ptr %instanceA, i32 0, i32 2
      %4 = load i32, ptr %3, align [filtered]
      store i32 %4, ptr %localOut, align [filtered]
      ret void
    }

    ; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: write)
    declare void @llvm.memset.p0.i64(ptr writeonly captures(none), i8, i64, i1 immarg) #0

    attributes #0 = { nocallback nofree nounwind willreturn memory(argmem: write) }
    "#);
}

#[test]
fn regular_pointers_to_function_blocks_are_called_directly() {
    let result = codegen(
        r"
        FUNCTION_BLOCK A
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                fooPtr: POINTER TO A;
            END_VAR

            fooPtr^();
        END_FUNCTION
        ",
    );

    filtered_assert_snapshot!(result, @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    define void @A(ptr %0) {
    entry:
      %this = alloca ptr, align [filtered]
      store ptr %0, ptr %this, align [filtered]
      ret void
    }

    define void @main() {
    entry:
      %fooPtr = alloca ptr, align [filtered]
      store ptr null, ptr %fooPtr, align [filtered]
      %deref = load ptr, ptr %fooPtr, align [filtered]
      call void @A(ptr %deref)
      ret void
    }
    "#);
}
