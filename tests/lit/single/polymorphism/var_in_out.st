// RUN: %COMPILE %s && %RUN | %CHECK %s

FUNCTION_BLOCK A
    METHOD alpha
        printf('A::alpha$N');
    END_METHOD

    PROPERTY_GET name : STRING
        name := 'A::name';
    END_PROPERTY

    printf('A::body$N');
END_FUNCTION_BLOCK

FUNCTION_BLOCK B EXTENDS A
    METHOD alpha
        printf('B::alpha$N');
    END_METHOD

    PROPERTY_GET name : STRING
        name := 'B::name';
    END_PROPERTY

    printf('B::body$N');
END_FUNCTION_BLOCK

FUNCTION_BLOCK Caller
    VAR_IN_OUT
        instance: A;
    END_VAR

    instance();
    instance.alpha();
    printf('%s$N', REF(instance.name));
END_FUNCTION_BLOCK

FUNCTION callInOut
    VAR_IN_OUT
        instance: A;
    END_VAR

    instance.alpha();
END_FUNCTION

FUNCTION forwardInOut
    VAR_IN_OUT
        instance: A;
    END_VAR

    callInOut(instance);
END_FUNCTION

FUNCTION callRefInput
    VAR_INPUT {ref}
        instance: A;
    END_VAR

    instance.alpha();
END_FUNCTION

FUNCTION main
    VAR
        instanceA: A;
        instanceB: B;
        caller: Caller;
    END_VAR

    // CHECK: A::body
    // CHECK: A::alpha
    // CHECK: A::name
    caller(instance := instanceA);

    // CHECK: B::body
    // CHECK: B::alpha
    // CHECK: B::name
    caller(instance := instanceB);

    // CHECK: A::alpha
    // CHECK: B::alpha
    callInOut(instanceA);
    callInOut(instanceB);

    // CHECK: B::alpha
    forwardInOut(instanceB);

    // CHECK: B::alpha
    callRefInput(instanceB);
END_FUNCTION
