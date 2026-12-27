// RUN: %COMPILE %s && %RUN | %CHECK %s
//
// ADD and SUB with a `REF(x)` as first argument are the pointer arithmetic of the `+` and `-` operators.

FUNCTION main
VAR
    arr : ARRAY[0..3] OF DINT := [10, 20, 30, 40];
    pt  : REF_TO DINT;
    viaOperator : REF_TO DINT;
END_VAR

pt := ADD(REF(arr[1]), 1);
viaOperator := REF(arr[1]) + 1;
// CHECK: ADD=1 30
printf('ADD=%d %d$N', pt = viaOperator, pt^);

pt := SUB(REF(arr[1]), 1);
viaOperator := REF(arr[1]) - 1;
// CHECK: SUB=1 10
printf('SUB=%d %d$N', pt = viaOperator, pt^);

pt := ADD(REF(arr[0]), 1, 2);
viaOperator := REF(arr[0]) + 1 + 2;
// CHECK: chain=1 40
printf('chain=%d %d$N', pt = viaOperator, pt^);
END_FUNCTION
