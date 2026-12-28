// Library without methods or inheritance: FB_A calls its VAR_IN_OUT parameter. The library does not know
// whether a consumer passes a derived instance, so the call must go through the virtual table.

FUNCTION_BLOCK FB_B
    printf('FB_B body$N');
END_FUNCTION_BLOCK

FUNCTION_BLOCK FB_A
VAR_IN_OUT
    target : FB_B;
END_VAR
    target();
END_FUNCTION_BLOCK
