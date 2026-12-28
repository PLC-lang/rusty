VAR_GLOBAL CONSTANT
    word_in_int : INT := WORD#40000;
    from_int : LINT := word_in_int;
    udint_in_dint : DINT := UDINT#4294967295;
    from_dint : LINT := udint_in_dint;
    negated_udint : LINT := -UDINT#1;
    negated_byte : LINT := -BYTE#1;
    not_byte : LINT := NOT BYTE#0;
    tenth : REAL := 0.1;
    wide : LREAL := tenth;
END_VAR

FUNCTION inlined_from_int : LINT
    inlined_from_int := from_int;
END_FUNCTION

FUNCTION inlined_from_dint : LINT
    inlined_from_dint := from_dint;
END_FUNCTION

FUNCTION inlined_negated_udint : LINT
    inlined_negated_udint := negated_udint;
END_FUNCTION

FUNCTION inlined_negated_byte : LINT
    inlined_negated_byte := negated_byte;
END_FUNCTION

FUNCTION inlined_not_byte : LINT
    inlined_not_byte := not_byte;
END_FUNCTION

FUNCTION inlined_wide : LREAL
    inlined_wide := wide;
END_FUNCTION
