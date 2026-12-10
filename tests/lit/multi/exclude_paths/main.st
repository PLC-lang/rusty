FUNCTION main : DINT
    printf('result=%d$N', helper());
    // CHECK: result=42
    main := 0;
END_FUNCTION
