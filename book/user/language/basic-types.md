# Basic Types

Numbers, bits, and truth values. Every other type in the language is built from these.


## Integers

Eight integer types, four signed and four unsigned:

| Type | Size | Range |
|---|---|---|
| `SINT` | 8 bit | -128 to 127 |
| `USINT` | 8 bit | 0 to 255 |
| `INT` | 16 bit | -32 768 to 32 767 |
| `UINT` | 16 bit | 0 to 65 535 |
| `DINT` | 32 bit | -2 147 483 648 to 2 147 483 647 |
| `UDINT` | 32 bit | 0 to 4 294 967 295 |
| `LINT` | 64 bit | -9 223 372 036 854 775 808 to 9 223 372 036 854 775 807 |
| `ULINT` | 64 bit | 0 to 18 446 744 073 709 551 615 |

`DINT` is the type to reach for. It is the type that the compiler gives to a whole-number literal, and only a literal too large for 32 bits becomes a `LINT`. Next to an operand of another type, a literal can take that operand's type instead; see [mixed types](expressions.md#mixed-types).

A literal can be written in another base, and `_` between two digits groups them:

```iecst
i1: DINT := 42;
i2: DINT := 2#101010;     (* binary *)
i3: DINT := 8#52;         (* octal *)
i4: DINT := 16#2A;        (* hexadecimal *)
i5: DINT := 1_000_000;
```

Integer division cuts towards zero and never produces a fraction: `7 / 2` is `3` and `-7 / 2` is `-3`. `MOD` gives the rest of that division, so `7 MOD 2` is `1` and `-7 MOD 2` is `-1`.


## BOOL

`BOOL` holds `TRUE` or `FALSE` and takes one byte. It is the type of every condition in `IF`, `WHILE`, and `UNTIL`.

An integer in a condition is accepted and counts as true when it is not zero. The compiler warns and asks you to add an `=` or a `<>` operator, so that the test says what it means:

```iecst
IF level THEN        (* accepted, with a warning *)
IF level <> 0 THEN   (* the same test, and it says so *)
```

`BOOL` is not a number. A `TRUE` or `FALSE`, the result of a comparison, or one bit of a bit string cannot be stored in an integer, a real, or a bit string. The compiler rejects the assignment, and the standard library converts when you need a `0` or a `1`:

```iecst
VAR
    ready: BOOL;
    count: DINT;
END_VAR

count := ready;                 (* error[E037]: Invalid assignment: cannot assign 'BOOL' to 'DINT' *)
count := BOOL_TO_DINT(ready);   (* 1 when ready is TRUE, 0 otherwise *)
```

The other direction takes the digits `0` and `1`, which are the two `BOOL` values written as numbers, and rejects every other constant integer value: a literal, an expression of literals such as `1 + 1`, a typed literal such as `INT#5`, a `CONSTANT` variable named without a prefix, or an enum value. An expression of literals that overflows its type, and a constant whose type cannot hold its value, are not judged by their value, and they get the conversion warnings. The same applies to a constant that gets its value, also through other constants, from an enum value that the base type of its enum cannot hold, such as `c : INT := big` for `big := -(255)` in an enum of `SINT`, because the compiler already kept only the low bits of that value. An enum value that the base type of its enum cannot hold is judged by the low bits that the base type keeps: `big := -(254)` in an enum of `SINT` is the value 2. An enum value that gets its value from a value of another enum, such as `copied := Small#wrapped` in an enum of `INT`, can also keep only the low bits that the base type of that other enum keeps. This occurs when the other enum is declared after the enum of `copied`: for `wrapped := -(255)` in an enum of `SINT`, `copied` is then the value 1, and a constant that gets its value from `copied` is not judged. Give such a value in the range of both base types. An enum value that the compiler reports as an overflow (E039), such as `big := 254`, has no value and is not judged. An integer variable, a constant named with a prefix such as `mainProg.limit`, arithmetic on a typed literal or a constant such as `limit + 1`, and a typed literal or constant with the value `0` or `1` are accepted with conversion warnings: a downcast warning (E067) when the type is wider than `BOOL`, and a warning that a number is used as a `BOOL` (E165) unless the value is an enum value. Like every downcast, the conversion keeps the low bits of the value, so it does not test "is not zero". Write the comparison when that is what you mean:

```iecst
ready := 1;             (* TRUE *)
ready := 5;             (* error[E037]: Invalid assignment: cannot assign the value 5 to 'BOOL' *)
ready := 1 + 1;         (* error[E037]: Invalid assignment: cannot assign the value 2 to 'BOOL' *)
ready := count;         (* warning[E165]: Implicit conversion from 'DINT' to 'BOOL' mixes BOOL with a numeric type. *)
ready := count <> 0;    (* the test, and it says so *)
```


## Bit strings

Four types that mean "a sequence of bits", not "a number":

| Type | Size |
|---|---|
| `BYTE` | 8 bit |
| `WORD` | 16 bit |
| `DWORD` | 32 bit |
| `LWORD` | 64 bit |

Use them for flags, masks, and values that come from hardware. `AND`, `OR`, `XOR`, and `NOT` work on them bit by bit, and the [hardware access](hardware-access.md) chapter shows how to read a single bit out of one.

```iecst
VAR
    flags: BYTE := 2#0000_1100;
    mask: BYTE := 16#0F;
    result: BYTE;
END_VAR

result := flags AND mask;   (* 2#0000_1100 *)
```


## Reals

`REAL` is 32 bits wide and `LREAL` is 64. A literal with a decimal point or an exponent is a real:

```iecst
r1: REAL := 1.5;
r2: LREAL := 1.0e-9;
```

A `REAL` keeps about seven decimal digits, which is less than a `DINT` needs. A large whole number does not survive a trip through a `REAL`: `123456789` comes back as `123456792`.


## Conversion between types

The compiler converts a value to a wider type of the same family by itself:

```iecst
VAR
    small: INT := 300;
    big: DINT;
END_VAR

big := small;   (* fine, every INT fits in a DINT *)
```

The other direction also compiles, but the value can change, so the compiler warns:

```iecst
VAR
    small: INT := 300;
    tiny: SINT;
END_VAR

tiny := small;   (* warning[E067]: Implicit downcast from 'INT' to 'SINT'. *)
```

Here `tiny` keeps the low eight bits of 300, which is 44. Write the conversion yourself when the narrowing is intended. The standard library has a function for every pair of types, named after them:

```iecst
tiny := INT_TO_SINT(small);
```

> [!NOTE]
> The conversion functions live in the standard library, so a project that calls one, for example `INT_TO_SINT`, must link `iec61131std`. See [Linking and Libraries](../building/linking.md).

A conversion between a signed and an unsigned type warns as well when the target cannot hold every value of the source, even when it is not narrower. A negative value becomes a large positive one, and a large unsigned value becomes negative. The bit strings count as unsigned. An integer literal without a type is judged by its value, so `5` fits an unsigned type and `-1` does not:

```iecst
VAR
    offset: DINT := -1;
    count: UDINT;
    wide: LINT;
END_VAR

count := offset;   (* warning[E160]: Implicit conversion from 'DINT' to 'UDINT' may change the sign. *)
count := 5;        (* fine, the value fits *)
wide := count;     (* fine, every UDINT fits in a LINT *)
```

A value also crosses between the two families. An integer becomes a real without a warning as long as the real holds every value of the integer, which a `REAL` does up to `INT` and `UINT` and an `LREAL` up to `DINT` and `UDINT`. A wider integer loses digits on the way and warns (E162). A real becomes an integer with the same downcast warning, and a second one that the fraction is cut off (E163). Two standard functions say which result you want:

```iecst
VAR
    r: REAL := 2.7;
    n: DINT;
END_VAR

n := REAL_TO_DINT(r);   (* 3, the nearest whole number *)
n := TRUNC_DINT(r);     (* 2, the fraction is cut off *)
```

A type name with `#` in front of a value states the type of that value. On a literal it decides how the literal is read, and on a variable it converts:

```iecst
x := DINT#16#2A;    (* the literal 16#2A, as a DINT *)
y := DINT#small;    (* small, converted to DINT *)
z := DINT#TRUE;     (* error[E054]: Literal true is not compatible to DINT *)
```

The literal must be a value of the type in front of it: `DINT#1.5` and `DINT#TRUE` are rejected, because neither a real nor a `BOOL` is a `DINT`.


## What's next

The next chapter is about [text](text.md): the two string types, their length, and what you can do with them.
