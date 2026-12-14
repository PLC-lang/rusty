// RUN: %COMPILE %s && %RUN | %CHECK %s
// A constructor assigns the initial values in the order of the declarations. An array element
// that reads a variable declared after the array gets the value that the variable has at that time.
PROGRAM prog
VAR
    before : ARRAY[0..1] OF DINT := [2(late)];
    late : DINT := 5;
    after : ARRAY[0..1] OF DINT := [2(late)];
END_VAR
END_PROGRAM

FUNCTION_BLOCK fb
VAR
    before : ARRAY[0..1] OF DINT := [2(late)];
    late : DINT := 5;
    after : ARRAY[0..1] OF DINT := [2(late)];
END_VAR
END_FUNCTION_BLOCK

VAR_GLOBAL
    global_before : ARRAY[0..1] OF DINT := [2(global_late)];
    global_late : DINT := 5;
    global_instance : fb;
END_VAR

FUNCTION main : DINT
VAR
    stack_instance : fb;
END_VAR
    // The static data of a program, a global variable and a global instance holds the constant
    // initial value of the later variable before the constructor runs
    printf('%d %d %d %d$N', prog.before[0], prog.before[1], prog.after[0], prog.after[1]);  // CHECK: 5 5 5 5
    printf('%d %d$N', global_before[0], global_before[1]);  // CHECK: 5 5
    printf('%d %d %d %d$N', global_instance.before[0], global_instance.before[1], global_instance.after[0], global_instance.after[1]);  // CHECK: 5 5 5 5

    // The memory of a stack instance is zero until the constructor assigns the later variable
    printf('%d %d %d %d$N', stack_instance.before[0], stack_instance.before[1], stack_instance.after[0], stack_instance.after[1]);  // CHECK: 0 0 5 5
    main := 0;
END_FUNCTION
