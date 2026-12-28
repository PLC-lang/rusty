# Variables

A variable holds a value while the program runs. Where you declare it decides how long the value lives and which code can see it.

A variable is declared inside a variable block, with a name, a type, and an optional initial value. Several names can share one declaration:

```iecst
VAR
    count: DINT := 1;
    x, y, z: REAL;
    name: STRING[20] := 'motor';
END_VAR
```

Assignment uses `:=`, and it works in one direction only. `a := b` writes the value of `b` into `a`, never the value of `a` into `b`.


## Where a variable lives

`VAR` inside a POU declares data of that POU. In a function block or a program the data survives the call; in a function it exists for the call only.

`VAR_TEMP` declares data that exists for one call, also in a function block. Use it for a value that you compute and use inside the body and that must not survive.

`VAR_GLOBAL` stands outside every POU and declares data of the whole project:

```iecst
VAR_GLOBAL
    cycleTime: TIME := T#10ms;
END_VAR
```

A global is visible everywhere, and the POU that uses it declares nothing.

The blocks that declare parameters, `VAR_INPUT`, `VAR_OUTPUT`, and `VAR_IN_OUT`, belong to the POU that they are written in. The chapters on [functions](functions.md) and [function blocks](function-blocks.md) explain them.

> [!NOTE]
> `VAR_EXTERNAL` is parsed, and the compiler warns that the block has no effect. It is not necessary, because a global is visible without it.


## Constants

Write `CONSTANT` on the block and every variable in it becomes a constant. An assignment to one is rejected:

```iecst
VAR_GLOBAL CONSTANT
    MAX_SIZE: INT := 99;
    MIN_LEN: INT := 1;
END_VAR
```

Constants are the way to give a name to a number that appears in declarations, because a constant can be used where the compiler needs a value before the program runs, for example in the bounds of an array.


## Retained variables

A control system loses its memory when it loses power. `RETAIN` marks the variables that must survive that:

```iecst
PROGRAM Main
    VAR RETAIN
        partsProduced: DINT;
    END_VAR
    VAR NON_RETAIN
        scratch: DINT;
    END_VAR
END_PROGRAM
```

The compiler puts retained variables into a section of the binary that is called `.retain`, and leaves the rest to the target. `NON_RETAIN` states the normal behavior, which is also the default.

> [!NOTE]
> `RETAIN` needs explicit handling in the runtime that manages the project. The compiler only marks the storage. It does not save the section, it does not restore it, and the start-up code writes the declared initial value into the section at every start.


## Initial values

An initial value is computed while the program is compiled, so it can use literals, constants, and expressions of them, but nothing that is only known while the program runs:

```iecst
VAR_GLOBAL CONSTANT
    MIN_LEN: INT := 1;
    MAX_LEN: INT := 100;
    SIZE: INT := MAX_LEN - MIN_LEN;
END_VAR
```

An initial value follows the same rules as an assignment in the body. Its type must fit the type of the variable, and a value that does not fit is rejected at the declaration, with the error that the same assignment gets in the body. A narrowing warns in the same way. The rule holds for every declaration, also for a member of a struct and for every element of an array list:

```iecst
VAR
    name: STRING := 3;                          (* error[E037]: Invalid assignment: cannot assign 'DINT' to 'STRING' *)
    count: DINT := TRUE;                        (* error[E037]: Invalid assignment: cannot assign 'BOOL' to 'DINT' *)
    half: INT := 1.5;                           (* warning[E163]: Implicit conversion from 'REAL' to 'INT' truncates the value. *)
    levels: ARRAY[0..1] OF REAL := [1, TRUE];   (* error[E037]: Invalid assignment: cannot assign 'BOOL' to 'REAL' *)
END_VAR
```

The [basic types](basic-types.md#conversion-between-types) chapter lists which conversions are silent, which warn, and which are rejected.

The compiler computes the initial value of a constant with the full value of each operation, and then keeps the part that the type of the constant holds. A subrange type holds the values of its base type. An operation does not wrap at the size of its operands, as it does in the body:

```iecst
VAR_GLOBAL CONSTANT
    wide: LINT := UDINT#4294967295 + UDINT#1;   (* 4294967296 *)
    narrow: DINT := UDINT#4294967295 + UDINT#1; (* 0, warning[E039]: This will overflow for type DINT *)
END_VAR
```

Two results are no constant values, and a constant whose last operation has such a result is rejected: a negative result of two unsigned operands, and a result that the 64-bit range of the type of the operation does not hold. The negation of a signed value is such an operation too. An integer literal without a type prefix has no sign, so `9223372036854775807 + 1` is a constant value for a `ULINT`. The negation of a value with a type is a signed operand, also when the value is unsigned, so `9223372036854775807 - (-UDINT#1)` is rejected. The operators `AND`, `OR` and `XOR` on integers are judged like the arithmetic operators. An operation that is an operand of another operation is not judged, it keeps its full value. A variable that is not a constant accepts both results, with the value that the operation has in the body:

```iecst
VAR_GLOBAL CONSTANT
    below: LINT := UDINT#0 - UDINT#1;           (* error[E033]: Unresolved constant `below` variable: A negative result of unsigned operands is no constant value *)
    above: LINT := LINT#9223372036854775807 + 1; (* error[E033]: Unresolved constant `above` variable: A result out of the 64-bit range of its type is no constant value *)
    signed: LINT := LINT#0 - UDINT#1;           (* -1, one operand is signed *)
    operand: UDINT := UDINT#5 - UDINT#10 + 20;  (* 15, the last operation has a constant value *)
END_VAR

VAR_GLOBAL
    wrapped: LINT := UDINT#0 - UDINT#1;         (* 4294967295 *)
END_VAR
```

The elements of an array initializer are computed like constants, with the full value of each operation, and are never rejected. A negative result of two unsigned operands in the last operation of an element is cut to the type of that operation. As a result, an element can differ from the same expression in the body, and from the initial value of a variable that is not an array:

```iecst
VAR_GLOBAL CONSTANT
    big: UDINT := 4000000000;
END_VAR

VAR_GLOBAL
    sum: LINT := big + big;                     (* 3705032704, as in the body *)
    sums: ARRAY[0..0] OF LINT := [big + big];   (* 8000000000 *)
END_VAR
```

A variable without an initial value is not undefined. It gets the initial value of its type if the type has one, and zero otherwise: `0` for numbers, `FALSE` for `BOOL`, the empty string for text, and the same rule for every element of an array and every member of a struct.

An array takes a list, a struct takes its members by name:

```iecst
VAR
    values: ARRAY[0..4] OF DINT := [1, 2, 3, 4, 5];
    origin: Point := (x := 0, y := 0);
END_VAR
```

A list that is shorter than the array fills the rest with the default value of the element type, and the compiler warns so that you notice.

In a program or function block, the list of an array can use the constants of that program or function block, but not its other variables:

```iecst
PROGRAM mainProg
VAR CONSTANT
    START: DINT := 5;
END_VAR
VAR
    offset: DINT := 2;
    fixed: ARRAY[0..1] OF DINT := [START, START + 1];
    moving: ARRAY[0..1] OF DINT := [2(offset)];   (* error[E033]: Unresolved constant `moving` variable: `offset` is no const reference *)
END_VAR
END_PROGRAM
```

A list that uses such a constant must be constant as a whole, and it must use the constant by its name. A list that mixes it with a variable, as in `[START, global_counter]`, or that reads a part of it, as in `[LIMITS[0], 1]`, is not supported.

Values that are addresses, such as `REF(x)`, are not constants and cannot be written into the static data of a program. Such a variable starts as a null pointer, and the compiler emits start-up code that sets it before the first call of your code. The [pointers](pointers.md) chapter explains `REF` and the types that hold an address.


## What's next

Variables need types. The next chapter introduces the [basic types](basic-types.md): numbers, bits, and truth values.
