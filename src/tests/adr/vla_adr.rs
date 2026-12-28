//! ST supports the concept of Variable Length Arrays (VLA), allowing users to pass array arguments of
//! different sizes to a function, function-block or method POU. These VLAs can be declared using an asterisk
//! instead of a range statement, such that `arr : ARRAY[*] OF DINT` is a valid declaration. Any POU with
//! either a INPUT, OUTPUT or INOUT variable block thereby accepts a 1D array of type DINT as an argument.

use crate::{
    resolver::AnnotationMap,
    test_utils::tests::{annotate_with_ids, codegen, index_with_ids},
    tests::adr::util_macros::{annotate, deconstruct_call_statement},
};
use plc_util::filtered_assert_snapshot;
/// While declared as an array, VLAs are internally expanded into so called fat-pointer structs. These structs
/// carry two metadata fields, namely (1) a pointer to an array and (2) an array with information about the
/// pointed array's dimensions and sizes. These fields and how they're populated will be explained in the
/// [`pass`] test, here we just want to showcase how these VLAs are represented internally in the index.
#[test]
fn representation() {
    let (_, _, index) = annotate!(
        r"
        FUNCTION foo : DINT
            VAR_INPUT {ref}
                arr : ARRAY[*] OF DINT;
            END_VAR
        END_FUNCTION
        "
    );

    // The probably most interesting entry here is the `source` field, indicating that the given struct is a
    // VLA with one dimension of type DINT.
    insta::assert_debug_snapshot!(index.find_effective_type_by_name("__foo_arr").unwrap(),
    @r#"
    DataType {
        name: "__foo_arr",
        initial_value: None,
        information: Struct {
            name: "__foo_arr",
            members: [
                VariableIndexEntry {
                    name: "struct_vla_dint_1",
                    qualified_name: "__foo_arr.struct_vla_dint_1",
                    initial_value: None,
                    argument_type: ByVal(
                        Input,
                    ),
                    is_constant: false,
                    is_var_external: false,
                    is_retain: false,
                    data_type_name: "__ptr_to___foo_arr_vla_1_dint",
                    location_in_parent: 0,
                    linkage: Internal,
                    binding: None,
                    source_location: SourceLocation {
                        span: None,
                    },
                    varargs: None,
                    is_synthetic_return_ref: false,
                },
                VariableIndexEntry {
                    name: "dimensions",
                    qualified_name: "__foo_arr.dimensions",
                    initial_value: None,
                    argument_type: ByVal(
                        Input,
                    ),
                    is_constant: false,
                    is_var_external: false,
                    is_retain: false,
                    data_type_name: "__bounds___foo_arr_vla_1_dint",
                    location_in_parent: 1,
                    linkage: Internal,
                    binding: None,
                    source_location: SourceLocation {
                        span: None,
                    },
                    varargs: None,
                    is_synthetic_return_ref: false,
                },
            ],
            source: Internal(
                VariableLengthArray {
                    inner_type_name: "DINT",
                    ndims: 1,
                },
            ),
        },
        nature: __VLA,
        location: SourceLocation {
            span: Range(3:22 - 3:38),
            file: Some(
                "<internal>",
            ),
        },
        linkage: Internal,
    }
    "#);

    // Pointer to `__foo_arr_vla_1_dint`, which translates to...
    insta::assert_debug_snapshot!(index.find_effective_type_by_name("__ptr_to___foo_arr_vla_1_dint").unwrap(),
    @r#"
    DataType {
        name: "__ptr_to___foo_arr_vla_1_dint",
        initial_value: None,
        information: Pointer {
            name: "__ptr_to___foo_arr_vla_1_dint",
            inner_type_name: "__foo_arr_vla_1_dint",
            auto_deref: None,
            type_safe: true,
            is_function: false,
        },
        nature: Any,
        location: SourceLocation {
            span: Range(3:22 - 3:38),
            file: Some(
                "<internal>",
            ),
        },
        linkage: Internal,
    }
    "#);

    // ...an array of type DINT with its dimensions unknown at compile time
    insta::assert_debug_snapshot!(index.find_effective_type_by_name("__foo_arr_vla_1_dint").unwrap(),
    @r#"
    DataType {
        name: "__foo_arr_vla_1_dint",
        initial_value: None,
        information: Array {
            name: "__foo_arr_vla_1_dint",
            inner_type_name: "DINT",
            dimensions: [
                Dimension {
                    start_offset: Undetermined,
                    end_offset: Undetermined,
                },
            ],
        },
        nature: __VLA,
        location: SourceLocation {
            span: None,
        },
        linkage: BuiltIn,
    }
    "#);

    // Finally the dimensions array, which is being populated at runtime; see [`pass`]
    insta::assert_debug_snapshot!(index.find_effective_type_by_name("__bounds___foo_arr_vla_1_dint").unwrap(),
    @r#"
    DataType {
        name: "__bounds___foo_arr_vla_1_dint",
        initial_value: None,
        information: Array {
            name: "__bounds___foo_arr_vla_1_dint",
            inner_type_name: "DINT",
            dimensions: [
                Dimension {
                    start_offset: ConstExpression(
                        Index {
                            index: 0,
                            generation: 0,
                        },
                    ),
                    end_offset: ConstExpression(
                        Index {
                            index: 1,
                            generation: 0,
                        },
                    ),
                },
            ],
        },
        nature: Any,
        location: SourceLocation {
            span: Range(3:22 - 3:38),
            file: Some(
                "<internal>",
            ),
        },
        linkage: Internal,
    }
    "#);
}

/// Because VLAs are internally handled as structs, they'll naturally also translate into LLVM structs.
#[test]
fn declare() {
    let src = "
        FUNCTION foo : DINT
            VAR_INPUT {ref}
                arr : ARRAY[*] OF DINT;
            END_VAR
            arr[0] := 42;
        END_FUNCTION
    ";

    assert!(codegen(src).contains("%__foo_arr = type { ptr, [2 x i32] }"));
}

/// VLAs (in RuSTy) are defined to be always by-ref, meaning POUs accepting VLAs expect a pointer to a struct.
/// To satisfy that constraint, any array passed to such a POU needs to be first wrapped inside a struct
/// with their fields populated. Therefore, whenever we encounter such situations we first stack-allocate
/// a struct then pass (1) the array's address and (2) an array consisting of the dimensions'
/// {start,end}-offset.
/// XXX: It would be ideal to only stack allocate once instead of allocating with every POU call
#[test]
fn pass() {
    let src = "
        FUNCTION main : DINT
            VAR
                local : ARRAY[0..5] OF DINT;
            END_VAR

            foo(local);
        END_FUNCTION

        FUNCTION foo : DINT
            VAR_INPUT {ref}
                arr : ARRAY[*] OF DINT;
            END_VAR
        END_FUNCTION
    ";

    let (statements, annotations, index) = annotate!(src);
    let (_, local) = deconstruct_call_statement!(&statements[0]);

    // `local` is defined as an array of type DINT...
    insta::assert_debug_snapshot!(annotations.get_type(local[0], &index).unwrap(),
    @r#"
    DataType {
        name: "__main_local",
        initial_value: None,
        information: Array {
            name: "__main_local",
            inner_type_name: "DINT",
            dimensions: [
                Dimension {
                    start_offset: ConstExpression(
                        Index {
                            index: 0,
                            generation: 0,
                        },
                    ),
                    end_offset: ConstExpression(
                        Index {
                            index: 1,
                            generation: 0,
                        },
                    ),
                },
            ],
        },
        nature: Any,
        location: SourceLocation {
            span: Range(3:24 - 3:43),
            file: Some(
                "<internal>",
            ),
        },
        linkage: Internal,
    }
    "#);

    // ...but their type-hint indicates it should be VLA / fat-pointer struct. Such type-mismatches (for VLAs)
    // result in wrapping arrays into structs.
    let hint = annotations.get_type_hint(local[0], &index).unwrap();
    insta::assert_debug_snapshot!(index.find_elementary_pointer_type(&hint.information),
    @r#"
    Struct {
        name: "__foo_arr",
        members: [
            VariableIndexEntry {
                name: "struct_vla_dint_1",
                qualified_name: "__foo_arr.struct_vla_dint_1",
                initial_value: None,
                argument_type: ByVal(
                    Input,
                ),
                is_constant: false,
                is_var_external: false,
                is_retain: false,
                data_type_name: "__ptr_to___foo_arr_vla_1_dint",
                location_in_parent: 0,
                linkage: Internal,
                binding: None,
                source_location: SourceLocation {
                    span: None,
                },
                varargs: None,
                is_synthetic_return_ref: false,
            },
            VariableIndexEntry {
                name: "dimensions",
                qualified_name: "__foo_arr.dimensions",
                initial_value: None,
                argument_type: ByVal(
                    Input,
                ),
                is_constant: false,
                is_var_external: false,
                is_retain: false,
                data_type_name: "__bounds___foo_arr_vla_1_dint",
                location_in_parent: 1,
                linkage: Internal,
                binding: None,
                source_location: SourceLocation {
                    span: None,
                },
                varargs: None,
                is_synthetic_return_ref: false,
            },
        ],
        source: Internal(
            VariableLengthArray {
                inner_type_name: "DINT",
                ndims: 1,
            },
        ),
    }
    "#);

    // Finally here's the codegen for populating the struct, where we
    // 1. Stack-allocate a struct
    // 2. GEP the structs array and dimension field
    // 3. Populate them based on the information we have on `local`, i.e. 1D and (start, end)-offset = (0, 5)
    filtered_assert_snapshot!(codegen(src),
    @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %__foo_arr = type { ptr, [2 x i32] }

    define i32 @main() {
    entry:
      %main = alloca i32, align [filtered]
      %local = alloca [6 x i32], align [filtered]
      call void @llvm.memset.p0.i64(ptr align [filtered] %local, i8 0, i64 ptrtoint (ptr getelementptr ([6 x i32], ptr null, i32 1) to i64), i1 false)
      store i32 0, ptr %main, align [filtered]
      %auto_deref = load [6 x i32], ptr %local, align [filtered]
      %outer_arr_gep = getelementptr inbounds [6 x i32], ptr %local, i32 0, i32 0
      %vla_struct = alloca %__foo_arr, align [filtered]
      %vla_array_gep = getelementptr inbounds nuw %__foo_arr, ptr %vla_struct, i32 0, i32 0
      %vla_dimensions_gep = getelementptr inbounds nuw %__foo_arr, ptr %vla_struct, i32 0, i32 1
      store [2 x i32] [i32 0, i32 5], ptr %vla_dimensions_gep, align [filtered]
      store ptr %outer_arr_gep, ptr %vla_array_gep, align [filtered]
      %0 = load %__foo_arr, ptr %vla_struct, align [filtered]
      %vla_struct_ptr = alloca %__foo_arr, align [filtered]
      store %__foo_arr %0, ptr %vla_struct_ptr, align [filtered]
      %call = call i32 @foo(ptr %vla_struct_ptr)
      %main_ret = load i32, ptr %main, align [filtered]
      ret i32 %main_ret
    }

    define i32 @foo(ptr %0) {
    entry:
      %foo = alloca i32, align [filtered]
      %arr = alloca ptr, align [filtered]
      store ptr %0, ptr %arr, align [filtered]
      store i32 0, ptr %foo, align [filtered]
      %foo_ret = load i32, ptr %foo, align [filtered]
      ret i32 %foo_ret
    }

    ; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: write)
    declare void @llvm.memset.p0.i64(ptr writeonly captures(none), i8, i64, i1 immarg) #0

    attributes #0 = { nocallback nofree nounwind willreturn memory(argmem: write) }
    "#);
}

/// Accessing arrays for read- / write-operations works by gepping the structs array and dimension fields,
/// similar to how the codegen looks like in [`pass`]. However, arrays in ST are not always zero-indexed -
/// rather their offsets can be any number such as `foo : ARRAY[90..100] OF DINT;`, which we have to
/// adjust for LLVM. For example accessing the 6th element in ST would work with `foo[95]`, but
/// for LLVM to not segfault, we have to start at zero i.e. `foo[95 - 90]`. This is done at run-time, as can
/// be seen in the codegen.
#[test]
fn access() {
    let src = "
        FUNCTION foo : DINT
            VAR_INPUT {ref}
                arr : ARRAY[*] OF DINT;
            END_VAR

            arr[0] := 12345;
        END_FUNCTION
    ";

    filtered_assert_snapshot!(codegen(src),
    @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %__foo_arr = type { ptr, [2 x i32] }

    define i32 @foo(ptr %0) {
    entry:
      %foo = alloca i32, align [filtered]
      %arr = alloca ptr, align [filtered]
      store ptr %0, ptr %arr, align [filtered]
      store i32 0, ptr %foo, align [filtered]
      %deref = load ptr, ptr %arr, align [filtered]
      %vla_arr_gep = getelementptr inbounds nuw %__foo_arr, ptr %deref, i32 0, i32 0
      %vla_arr_ptr = load ptr, ptr %vla_arr_gep, align [filtered]
      %dim_arr = getelementptr inbounds nuw %__foo_arr, ptr %deref, i32 0, i32 1
      %start_idx_ptr0 = getelementptr inbounds [2 x i32], ptr %dim_arr, i32 0, i32 0
      %end_idx_ptr0 = getelementptr inbounds [2 x i32], ptr %dim_arr, i32 0, i32 1
      %start_idx_value0 = load i32, ptr %start_idx_ptr0, align [filtered]
      %end_idx_value0 = load i32, ptr %end_idx_ptr0, align [filtered]
      %tmpVar = sub i32 0, %start_idx_value0
      %arr_val = getelementptr inbounds i32, ptr %vla_arr_ptr, i32 %tmpVar
      store i32 12345, ptr %arr_val, align [filtered]
      %foo_ret = load i32, ptr %foo, align [filtered]
      ret i32 %foo_ret
    }
    "#);
}

/// Now that we have given an overview of how single-dimensional VLAs work, we'd now like to introduce
/// the implementation details of multi-dimensional variable-length arrays. While the construction and allocation of
/// the fat-pointer struct remains largely the same (the dimension array now has more elements), the array access operation
/// is vastly different - and more complex.
///
/// The accessor (`arr[0, 1]`) calculation mirrors the implementation of regular multi-dimensional arrays, with
/// one significant difference: it now has to be done at runtime.
///
/// For more information on multi-dimensional array access and architecture, see
/// - [`codegen::generators::expression_generator::generate_element_pointer_for_array`]
/// - https://plc-lang.github.io/rusty/arch/codegen.html#multi-dimensional-arrays
#[test]
fn multi_dimensional() {
    let src = "
        FUNCTION foo : DINT
            VAR_INPUT {ref}
                arr : ARRAY[*, *] OF DINT;
            END_VAR

            arr[0, 1] := 12345;
        END_FUNCTION
    ";

    // To increase readability of the generated IR, most values are named according to their purpose.
    // When dealing with a higher dimension-count or multiple access statements, the IR gets bloated really fast and
    // is borderline incomprehensible as a result, if not given readable names.
    filtered_assert_snapshot!(codegen(src),
    @r#"
    ; ModuleID = '<internal>'
    source_filename = "<internal>"
    target datalayout = "[filtered]"
    target triple = "[filtered]"

    %__foo_arr = type { ptr, [4 x i32] }

    define i32 @foo(ptr %0) {
    entry:
      %foo = alloca i32, align [filtered]
      %arr = alloca ptr, align [filtered]
      store ptr %0, ptr %arr, align [filtered]
      store i32 0, ptr %foo, align [filtered]
      %deref = load ptr, ptr %arr, align [filtered]
      %vla_arr_gep = getelementptr inbounds nuw %__foo_arr, ptr %deref, i32 0, i32 0
      %vla_arr_ptr = load ptr, ptr %vla_arr_gep, align [filtered]
      %dim_arr = getelementptr inbounds nuw %__foo_arr, ptr %deref, i32 0, i32 1
      %start_idx_ptr0 = getelementptr inbounds [4 x i32], ptr %dim_arr, i32 0, i32 0
      %end_idx_ptr0 = getelementptr inbounds [4 x i32], ptr %dim_arr, i32 0, i32 1
      %start_idx_value0 = load i32, ptr %start_idx_ptr0, align [filtered]
      %end_idx_value0 = load i32, ptr %end_idx_ptr0, align [filtered]
      %start_idx_ptr1 = getelementptr inbounds [4 x i32], ptr %dim_arr, i32 0, i32 2
      %end_idx_ptr1 = getelementptr inbounds [4 x i32], ptr %dim_arr, i32 0, i32 3
      %start_idx_value1 = load i32, ptr %start_idx_ptr1, align [filtered]
      %end_idx_value1 = load i32, ptr %end_idx_ptr1, align [filtered]
      %1 = sub i32 %end_idx_value0, %start_idx_value0
      %len_dim0 = add i32 1, %1
      %2 = sub i32 %end_idx_value1, %start_idx_value1
      %len_dim1 = add i32 1, %2
      %accum = alloca i32, align [filtered]
      store i32 1, ptr %accum, align [filtered]
      %load_accum = load i32, ptr %accum, align [filtered]
      %product = mul i32 %load_accum, %len_dim1
      store i32 %product, ptr %accum, align [filtered]
      %accessor_factor = load i32, ptr %accum, align [filtered]
      %adj_access0 = sub i32 0, %start_idx_value0
      %adj_access1 = sub i32 1, %start_idx_value1
      %accum1 = alloca i32, align [filtered]
      store i32 0, ptr %accum1, align [filtered]
      %multiply = mul i32 %adj_access0, %accessor_factor
      %load_accum2 = load i32, ptr %accum1, align [filtered]
      %accumulate = add i32 %load_accum2, %multiply
      store i32 %accumulate, ptr %accum1, align [filtered]
      %multiply3 = mul i32 %adj_access1, 1
      %load_accum4 = load i32, ptr %accum1, align [filtered]
      %accumulate5 = add i32 %load_accum4, %multiply3
      store i32 %accumulate5, ptr %accum1, align [filtered]
      %accessor = load i32, ptr %accum1, align [filtered]
      %arr_val = getelementptr inbounds i32, ptr %vla_arr_ptr, i32 %accessor
      store i32 12345, ptr %arr_val, align [filtered]
      %foo_ret = load i32, ptr %foo, align [filtered]
      ret i32 %foo_ret
    }
    "#);
}
