// RUN: %PLC --ir -Onone -o - %s | %CHECK_IR %s
// The initial value of a local variable is stored with the size of the variable, also when its expression has a
// larger type.
FUNCTION main : DINT
VAR
    fromTyped : BYTE := DWORD#7;
    fromNot : BYTE := NOT DWORD#256;
    single : REAL := LREAL#2.5;
    flag : BOOL := DWORD#1;
END_VAR
END_FUNCTION

// CHECK-LABEL: define i32 @main()
// CHECK-NOT: store i32 {{.*}}, ptr %from
// CHECK: store i8 7, ptr %fromTyped
// CHECK-NEXT: store i8 -1, ptr %fromNot
// CHECK-NEXT: store float 2.500000e+00, ptr %single
// CHECK-NEXT: store i8 1, ptr %flag
