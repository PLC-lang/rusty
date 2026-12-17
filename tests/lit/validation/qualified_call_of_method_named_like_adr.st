// RUN: not %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// The arguments of a method named like the built-in function ADR are checked against the
// parameters of the method.

FUNCTION_BLOCK Device
    METHOD ADR
        VAR_INPUT
            enable: BOOL;
        END_VAR
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        device: Device;
    END_VAR

    // CHECK: {{.*}}error[E037]: Invalid assignment: cannot assign the value 2 to 'BOOL'
    device.ADR(2);
END_FUNCTION
