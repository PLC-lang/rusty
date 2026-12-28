// RUN: %COMPILE %s && %RUN | %CHECK %s
// `p[0]` and `p^` are the same instance, so a call through either runs the override of the actual type.

FUNCTION_BLOCK Base
VAR
    count : DINT;
END_VAR
    METHOD name
        printf('Base::name$N');
    END_METHOD

    PROPERTY_GET value : DINT
        value := 1;
    END_PROPERTY

    count := count + 1;
    printf('Base %d$N', count);
END_FUNCTION_BLOCK

FUNCTION_BLOCK Child EXTENDS Base
    METHOD name
        printf('Child::name$N');
    END_METHOD

    PROPERTY_GET value : DINT
        value := 2;
    END_PROPERTY

    count := count + 10;
    printf('Child %d$N', count);
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    child : Child;
    bases : ARRAY[0..1] OF Base;
    p : POINTER TO Base;
END_VAR
    p := ADR(child);
    p^.name();  // CHECK: Child::name
    p[0].name(); // CHECK-NEXT: Child::name
    p^();       // CHECK-NEXT: Child 10
    p[0]();     // CHECK-NEXT: Child 20
    printf('%d %d$N', p^.value, p[0].value); // CHECK-NEXT: 2 2

    p := ADR(bases);
    p[1].name(); // CHECK-NEXT: Base::name
    p[1]();      // CHECK-NEXT: Base 1
    printf('%d %d$N', bases[0].count, bases[1].count); // CHECK-NEXT: 0 1
    main := 0;
END_FUNCTION
