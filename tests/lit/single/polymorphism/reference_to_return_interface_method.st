// RUN: %COMPILE %s && %RUN | %CHECK %s
// An interface method with a `REFERENCE TO` return type, called through the interface and through
// an interface that extends it
INTERFACE INumber
    METHOD number : REFERENCE TO INT
    END_METHOD
END_INTERFACE

INTERFACE IValues EXTENDS INumber
    METHOD name : REFERENCE TO STRING
    END_METHOD
END_INTERFACE

FUNCTION_BLOCK fb IMPLEMENTS IValues
    VAR
        numberValue : INT := 13;
        nameValue : STRING := 'hello';
    END_VAR

    METHOD number : REFERENCE TO INT
        number REF= numberValue;
    END_METHOD

    METHOD name : REFERENCE TO STRING
        name REF= nameValue;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        instance : fb;
        values : IValues;
        numberOnly : INumber;
    END_VAR

    values := instance;
    numberOnly := instance;

    // CHECK: 13
    printf('%d$N', values.number());

    // CHECK: hello
    printf('%s$N', REF(values.name()));

    // CHECK: 5
    printf('%d$N', LEN(values.name()));

    // CHECK: 13
    printf('%d$N', numberOnly.number());
END_FUNCTION
