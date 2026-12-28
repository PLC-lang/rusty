// RUN: %COMPILE %s && %RUN | %CHECK %s
// In a method, `THIS^` reads the constant of the function block, also when the method has a constant of the same
// name: in the initial value of a constant, in a CASE condition and in the body.

FUNCTION_BLOCK Fb
VAR CONSTANT
    flags : DWORD := 16#0101;
END_VAR

METHOD work
VAR_INPUT
    selector : DWORD;
END_VAR
VAR CONSTANT
    flags : DWORD := 16#0202;
    ofThis : DWORD := THIS^.flags;
    ofThisAccess : BYTE := THIS^.flags.%B1;
    ofMethod : DWORD := flags;
END_VAR
VAR
    branch : DINT;
END_VAR
    CASE selector OF
        THIS^.flags:    branch := 1;
        flags:          branch := 2;
    END_CASE

    printf('%d %d %d, body %d, branch %d$N', ofThis, ofThisAccess, ofMethod, THIS^.flags, branch);
END_METHOD
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    fb : Fb;
END_VAR
    fb.work(16#0101);   // CHECK: 257 1 514, body 257, branch 1
    fb.work(16#0202);   // CHECK-NEXT: 257 1 514, body 257, branch 2
    fb.work(0);         // CHECK-NEXT: 257 1 514, body 257, branch 0
END_FUNCTION
