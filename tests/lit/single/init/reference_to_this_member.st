// RUN: %COMPILE %s && %RUN | %CHECK %s

// The constructor of a function block reads its own variables through the instance, so a
// REFERENCE TO initializer can point to a variable of the block with THIS^.
FUNCTION_BLOCK fb
VAR
    x : DINT := 42;
    r : REFERENCE TO DINT REF= THIS^.x;
END_VAR
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    instance : fb;
END_VAR
    // CHECK: reference 42
    printf('reference %d$N', instance.r);
END_FUNCTION
