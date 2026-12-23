// RUN: %COMPILE %s && %RUN | %CHECK %s

// An array literal assigned in the body is assigned element by element, and each element binds by the
// type of the array like an assignment. A variable of a base function block wins over the member of
// the enum of a local variable, also in a method and for a variable of the enum type.
TYPE Mode : (Off, Idle);
END_TYPE

FUNCTION_BLOCK Base
VAR
    Idle : DINT := 7;
END_VAR
END_FUNCTION_BLOCK

FUNCTION_BLOCK Derived EXTENDS Base
VAR
    m : Mode;
    a : ARRAY[0..0] OF DINT;
END_VAR

METHOD get : DINT
VAR
    m : Mode;
    b : ARRAY[0..0] OF DINT;
END_VAR
    b := [Idle];
    get := b[0];
END_METHOD

    a := [Idle];
END_FUNCTION_BLOCK

FUNCTION_BLOCK EnumBase
VAR
    Idle : Mode := Mode#Off;
END_VAR
END_FUNCTION_BLOCK

FUNCTION_BLOCK EnumDerived EXTENDS EnumBase
VAR
    m : Mode;
    a : ARRAY[0..0] OF Mode;
END_VAR
    a := [Idle];
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    d : Derived;
    e : EnumDerived;
END_VAR
    d();
    e();
    // CHECK: array literal 7, 7, 0
    printf('array literal %d, %d, %d$N', d.a[0], d.get(), e.a[0]);
END_FUNCTION
