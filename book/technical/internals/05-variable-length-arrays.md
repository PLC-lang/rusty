# Variable-Length Arrays

A [fixed array](02-arrays.md) carries its bounds in its type. A variable-length array (VLA) parameter uses `*` instead: `ARRAY[*] OF DINT` accepts different one-dimensional `DINT` arrays. `ARRAY[*, *] OF INT` accepts two-dimensional `INT` arrays. The caller passes a small struct containing the array address and bounds. The callee uses these bounds to compute offsets at run time.

The example passes two arrays with different bounds to `sum` and a two-dimensional array to `fill`:

```iecst
FUNCTION sum: DINT
    VAR_IN_OUT
        values: ARRAY[*] OF DINT;
    END_VAR
    VAR
        i: DINT;
    END_VAR

    FOR i := LOWER_BOUND(values, 1) TO UPPER_BOUND(values, 1) DO
        sum := sum + values[i];
    END_FOR
END_FUNCTION

FUNCTION fill: DINT
    VAR_INPUT {ref}
        grid: ARRAY[*, *] OF INT;
    END_VAR

    grid[0, 1] := 7;
END_FUNCTION

PROGRAM main
    VAR
        small: ARRAY[0..2] OF DINT := [1, 2, 3];
        large: ARRAY[10..19] OF DINT;
        table: ARRAY[0..1, 0..2] OF INT;
        total: DINT;
    END_VAR

    total := sum(small);
    total := total + sum(large);
    fill(table);
END_PROGRAM
```


## Declaration

The parser produces an ordinary array type node with a flag that marks it as variable-length. The bounds are one placeholder node per `*`, so `ARRAY[*]` has one and `ARRAY[*, *]` has a list of two; the element type is a reference like in any array.

Pre-processing names these inline types `__sum_values` and `__fill_grid`, as it does for fixed arrays. The `{ref}` modifier marks an input as passed by reference. The Validation section explains allowed parameter forms and the behavior without this modifier.


## Index

A VLA does not become an array in the index. The indexer registers it as a struct with two members and a source marker that says what the struct stands for:

```rust,noplayground
Struct {
    /// The pre-processed type name, __sum_values
    name: TypeId,

    /// Two members: a pointer to the array and the bounds array
    members: Vec<VariableIndexEntry>,

    /// For a VLA: Internal(VariableLengthArray { inner_type_name, ndims })
    source: StructSource,
}
```

For `values: ARRAY[*] OF DINT`, the indexer creates four types. The main struct, `__sum_values`, has the nature `__VLA`, a marker used by resolution and validation.

The first member, `struct_vla_dint_1`, points to an array type with undetermined bounds. That type lets the resolver attach an array hint; codegen does not lay it out. The second member, `dimensions`, is a fixed `DINT` array with a lower and upper bound for each dimension:

```
__sum_values                       Struct, nature __VLA, source VariableLengthArray { DINT, 1 dim }
  .struct_vla_dint_1               __ptr_to___sum_values_vla_1_dint
  .dimensions                      __bounds___sum_values_vla_1_dint       ARRAY[0..1] OF DINT
__sum_values_vla_1_dint            Array of DINT, bounds Undetermined
__fill_grid                        Struct, nature __VLA, source VariableLengthArray { INT, 2 dims }
  .struct_vla_int_2                __ptr_to___fill_grid_vla_2_int
  .dimensions                      __bounds___fill_grid_vla_2_int         ARRAY[0..1, 0..1] OF DINT
```

The parameter entries do not point at the struct directly. Like every by-reference parameter, `sum.values` and `fill.grid` store an auto-dereferencing pointer type, `__auto_pointer_to___sum_values`, so that a body can write `values[i]` without a `^` (see [Index](../pipeline/02-index.md), Indexing a unit). The names of the helper types are built from the struct name, the dimension count, and the element type, so two VLA parameters never share them, even when their shapes agree.


## Annotations

Inside the callee, the VLA reference has a variable annotation for the struct type and a hint for the array behind its pointer. The hint permits indexing. The complete element access has the array's element type:

```
    sum := sum + values[i];
                 ^^^^^^^^^        { kind: Value,                                        resulting_type: "DINT" }
                 ^^^^^^           { kind: Variable, qualified_name: "sum.values",       resulting_type: "__sum_values",  hint: Variable "__sum_values_vla_1_dint" }
                        ^         { kind: Variable, qualified_name: "sum.i",            resulting_type: "DINT",          hint: None }

    grid[0, 1] := 7;
    ^^^^^^^^^^                    { kind: Value,                                        resulting_type: "INT" }
    ^^^^                          { kind: Variable, qualified_name: "fill.grid",        resulting_type: "__fill_grid",   hint: Variable "__fill_grid_vla_2_int" }
                  ^               { kind: Value,                                        resulting_type: "DINT",          hint: "INT" }
```

At the call site the argument is an ordinary fixed array, and it receives the argument hint of the parameter, the auto-dereferencing pointer to the VLA struct. The mismatch between the annotation (a fixed array) and the hint (a pointer to a VLA struct) is the signal codegen acts on:

```
    total := sum(small);
                 ^^^^^            { kind: Variable, qualified_name: "main.small",       resulting_type: "__main_small",  hint: Argument { resulting_type: "__auto_pointer_to___sum_values", position: 0 } }
```

`LOWER_BOUND` and `UPPER_BOUND` are built-in generic functions, declared as `FUNCTION LOWER_BOUND<U: __ANY_VLA, T: ANY_INT>: DINT`. Their annotation, validation, and codegen each order the arguments by the parameter names `ARR` and `DIM` first, so a named call such as `LOWER_BOUND(DIM := 1, ARR := values)` reaches them in declaration order. The argument for `ARR` is hinted with its own VLA type when it is one, and with the reserved placeholder type `__VLA` when it is not, so that the argument fails the type check with a readable name. The argument for `DIM` keeps its integer type, and the call is a `DINT` value.


## Lowering

No participant rewrites VLAs. The [loop desugarer](../participants/01-loop-desugar.md) turns the `FOR` of the example into a `WHILE TRUE` loop, which is why the IR below reads the lower bound once in front of the loop and the upper bound again on every iteration.


## Codegen

### Layout

The struct is laid out as declared: a pointer and an array of `i32` with two entries per dimension. The callee receives a pointer to it:

```llvm
%__sum_values = type { ptr, [2 x i32] }
%__fill_grid = type { ptr, [4 x i32] }

define i32 @sum(ptr %0)
define i32 @fill(ptr %0)
```

### Passing

The caller allocates the VLA struct on its stack when a fixed-array argument has a VLA parameter hint. It stores the first element's address and the array's known bounds. The address is that of the argument expression, so the argument can be any array: a variable, a member of a struct, a parameter that the caller got by reference, or the target of a pointer. Bounds follow declaration order, lower then upper for each dimension. For `sum(large)` and `fill(table)`:

```llvm
  %outer_arr_gep1 = getelementptr inbounds [10 x i32], ptr %large, i32 0, i32 0
  %vla_struct2 = alloca %__sum_values, align 8
  %vla_array_gep3 = getelementptr inbounds nuw %__sum_values, ptr %vla_struct2, i32 0, i32 0
  %vla_dimensions_gep4 = getelementptr inbounds nuw %__sum_values, ptr %vla_struct2, i32 0, i32 1
  store [2 x i32] [i32 10, i32 19], ptr %vla_dimensions_gep4, align 4
  store ptr %outer_arr_gep1, ptr %vla_array_gep3, align 8
  ...
  %call6 = call i32 @sum(ptr %vla_struct_ptr5)

  store [4 x i32] [i32 0, i32 1, i32 0, i32 2], ptr %vla_dimensions_gep10, align 4
  ...
  %call12 = call i32 @fill(ptr %vla_struct_ptr11)
```

The same call with `small` stores `[i32 0, i32 2]`. The callee only ever sees the struct, so `sum` compiles once and runs on both arrays.

> [!NOTE]
> **Developer note.** Each call site has two stack slots: the struct is built in the first (`%vla_struct`) and copied to the second (`%vla_struct_ptr`), whose address the callee gets. Both slots are allocated in the entry block of the caller, so a call of a function or a method in a loop uses the same slots in every iteration, also without optimization (`-Onone`). The body of `main` is one block, which is why the `alloca` instructions of the example stand next to the call. The wrap is done by the argument generator, for the arguments of functions and methods and for the `VAR_IN_OUT` of a function block.

An argument that is a VLA parameter of the caller already has a struct. The caller passes the address it got on to the callee, so the callee sees the bounds and the elements of the original array, and the struct stays in the frame of the POU that built it. For a function `forward` with the parameter `values: ARRAY[*] OF DINT`, the call `sum(values)` is:

```llvm
  %deref = load ptr, ptr %values, align 8
  %call = call i32 @sum(ptr %deref)
```

The structs `__forward_values` and `__sum_values` are two types with the same layout, because validation accepts the call only when the element type and the dimension count agree. The dereferenced pointer to a VLA (`target^` with `target: POINTER TO ARRAY[*] OF DINT`) is passed on in the same way.

A call of a function block builds the struct in the same way. It has no parameter to pass, so it stores the address of a struct in the `VAR_IN_OUT` member of the instance before the call. The instance keeps that address after the call, so the struct cannot be in a slot that the next run of the same call statement fills again: the call copies it to a third slot that it allocates at the position of the call. For an instance `f` of a function block `fb` whose only parameter is `a: ARRAY[*] OF DINT`, the call `f(arr)` ends with:

```llvm
  %0 = getelementptr inbounds %fb, ptr %f, i32 0, i32 1
  ...
  %vla_call_struct = alloca %__fb_a, align 8
  store %__fb_a %2, ptr %vla_call_struct, align 8
  store ptr %vla_call_struct, ptr %0, align 8
  call void @fb(ptr %f)
```

Two instances that one call statement binds to two arrays, such as `readers[i](values := rows[i])` in a loop, thus keep their own array. The cost is stack: without optimization each run of such a call statement takes one more struct until the caller returns.

The struct is in the stack frame of the caller. A method or an action that reads the parameter after that caller has returned reads a pointer that is no longer valid, also when the array itself still exists. A forwarded VLA is the exception in the good direction: `SUPER^(values := values)` in the body of a child stores the address that the child got, so the member still points to the struct of the original caller when the child body has returned.

### Element access

An access `values[i]` cannot use a constant offset, because the lower bound is a run-time value. Codegen loads the data pointer and the bounds from the struct, subtracts the lower bound from the index, and indexes the data pointer with the result:

```llvm
  %vla_arr_gep = getelementptr inbounds nuw %__sum_values, ptr %deref18, i32 0, i32 0
  %vla_arr_ptr = load ptr, ptr %vla_arr_gep, align 8
  %dim_arr = getelementptr inbounds nuw %__sum_values, ptr %deref18, i32 0, i32 1
  %start_idx_ptr0 = getelementptr inbounds [2 x i32], ptr %dim_arr, i32 0, i32 0
  %start_idx_value0 = load i32, ptr %start_idx_ptr0, align 4
  %tmpVar20 = sub i32 %load_i19, %start_idx_value0
  %arr_val = getelementptr inbounds i32, ptr %vla_arr_ptr, i32 %tmpVar20
  %load_tmpVar = load i32, ptr %arr_val, align 4
```

With bounds `10..19`, `values[10]` has offset zero. For several dimensions, codegen uses the same formula as [fixed arrays](02-arrays.md), but loads the bounds at run time. It subtracts each lower bound, multiplies by the lengths of later dimensions, and adds the results. For `grid[0, 1]`:

```llvm
  %1 = sub i32 %end_idx_value0, %start_idx_value0
  %len_dim0 = add i32 1, %1
  %2 = sub i32 %end_idx_value1, %start_idx_value1
  %len_dim1 = add i32 1, %2
  %adj_access0 = sub i32 0, %start_idx_value0
  %adj_access1 = sub i32 1, %start_idx_value1
  %multiply = mul i32 %adj_access0, %accessor_factor
  %multiply3 = mul i32 %adj_access1, 1
  %accessor = load i32, ptr %accum1, align 4
  %arr_val = getelementptr inbounds i16, ptr %vla_arr_ptr, i32 %accessor
  store i16 7, ptr %arr_val, align 2
```

Temporary stack slots named `accum` hold intermediate products and sums, which accounts for some of the extra IR.

### Bounds

`LOWER_BOUND(values, 1)` reads one entry of the dimensions array. Dimension `n` occupies entries `2(n-1)` and `2(n-1)+1`, so the lower bound of dimension 1 is entry 0 and the upper bound entry 1; a literal dimension gives a constant entry, an expression gives the same arithmetic at run time:

```llvm
  %dim = getelementptr inbounds nuw %__sum_values, ptr %deref, i32 0, i32 1
  %1 = getelementptr inbounds [2 x i32], ptr %dim, i32 0, i32 0
  %2 = load i32, ptr %1, align 4
```

No bounds check is generated for an element access; an index outside the passed array reads or writes past it, as it does for a fixed array.


## Validation

The validator keeps VLAs to the places where a struct of caller-owned storage makes sense. A VLA is accepted as `VAR_INPUT {ref}`, `VAR_OUTPUT`, or `VAR_IN_OUT` of a function or method, and as `VAR_IN_OUT` of a function block. Every other block of a function, a method, or a function block is rejected with E044, `Variable Length Arrays are not allowed to be defined as Local variables inside a Function`. E044 also rejects a VLA in a program, a global VLA, a VLA that is a member of a struct, a VLA that is the element type of an array, and a VLA that is the return type of a function or method. A by-value `VAR_INPUT` without `{ref}` in a function is only the warning E047, `Variable Length Arrays are always by-ref, even when declared in a by-value block`; the parameter is still passed as a pointer to the struct.

A named type such as `TYPE AnyLength: ARRAY[*] OF DINT; END_TYPE` is a VLA wherever it is used, so the same rules apply to a variable of that type. The resolver lists the helper types of a named VLA type as dependencies of the unit, because no variable declaration leads to them when no parameter uses the type.

A pointer to a VLA (`POINTER TO ARRAY[*] OF DINT`, `REF_TO ARRAY[*] OF DINT`) points to the struct, not to the array. The dereferenced pointer is a VLA: `target^[i]` and `UPPER_BOUND(target^, 1)` read through the struct, and `sum(target^)` passes it on. The pointer has the lifetime of the struct it points to.

> [!WARNING]
> A pointer to a VLA is only partly validated. `target := ADR(values)` binds it without a check, and `target := REF(values)` gets the warning E090 (`Pointers REF_TO ARRAY[*] OF DINT and __sum_values have different types` for the parameter `values` of `sum`), because the two VLA types have two names. The address of a fixed array is accepted in the same way, although no struct exists for it, and a bound read through such a pointer returns a random value. A `REFERENCE TO ARRAY[*]` can be declared but not bound: `r REF= values` is an invalid assignment (E037).

At a call, the argument is a fixed array or a VLA parameter of the caller, and it must match the parameter in element type and dimension count. The two element types are declared in two places and can have two names, such as `__main_names_` and `__MyFunc_Elements_` for two inline `STRING[255]`, so the validator compares their representation: aliases and subranges count as their base type, two strings agree in encoding and length, two arrays in bounds and element type, and two pointers in their target type. Every other pair must be the same type. `sum(ints)` with an `INT` array, `sum(grid)` with a two-dimensional array, and an `ARRAY[0..1] OF STRING[10]` for an `ARRAY[*] OF STRING[255]` are invalid assignments (E037), reported with the array types in the message. Inside a body, a VLA cannot be assigned to another VLA or to a fixed array (E037).

The same two-names situation exists between the declarations of one method: an interface, a base, and a child each give an inline `ARRAY[*] OF DINT` parameter a type of its own. The signature check for overrides and implementations (E112) therefore compares two VLA types by dimension count and element type.

An access must use as many indices as the VLA has dimensions (E045), and a literal dimension passed to `LOWER_BOUND` or `UPPER_BOUND` must be between one and the dimension count (E046). A fixed array passed to a bound function fails the generic constraint and is reported against the placeholder type as `cannot assign 'ARRAY[0..2] OF DINT' to 'VARIABLE LENGTH ARRAY'` (E037).


## At a glance

| Structured Text | Index | Annotation | LLVM |
|---|---|---|---|
| `values: ARRAY[*] OF DINT` (parameter) | struct `__<pou>_<var>` with a pointer and a bounds member, nature `__VLA`; the parameter holds an auto-dereferencing pointer to it | `Variable` of the struct, hinted with the placeholder array `__<pou>_<var>_vla_1_dint` | `{ ptr, [2 x i32] }`, passed as `ptr` |
| `ARRAY[*, *] OF INT` | same, with two dimensions in the source marker | same | `{ ptr, [4 x i32] }` |
| `f(small)` with `small: ARRAY[0..2] OF DINT` | | argument hinted with the pointer to the VLA struct | `alloca` of the struct, store data pointer and `[0, 2]`, pass its address |
| `values[i]` | | `Value` of the element type | load pointer and lower bound, `sub`, `getelementptr` |
| `grid[a, b]` | | `Value` of the element type | run-time lengths, normalized indices, multiply and accumulate |
| `LOWER_BOUND(values, 1)` | built-in generic `<U: __ANY_VLA, T: ANY_INT>` | `Value DINT`; the VLA argument hinted with its own type | load entry `2(n-1)` of the bounds array; `UPPER_BOUND` entry `2(n-1)+1` |
