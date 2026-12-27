// RUN: %COMPILE %s && %RUN | %CHECK %s
// A function block instance wins over a global program of its name.

PROGRAM step
    printf('program step$N');
END_PROGRAM

FUNCTION_BLOCK Stepper
    printf('instance step$N');
END_FUNCTION_BLOCK

FUNCTION main: DINT
    VAR
        step: Stepper;
    END_VAR

    step(); // CHECK: instance step
END_FUNCTION
