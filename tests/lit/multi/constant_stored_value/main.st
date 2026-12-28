{external}
VAR_GLOBAL
    from_int : LINT;
    from_dint : LINT;
    negated_udint : LINT;
    negated_byte : LINT;
    not_byte : LINT;
    wide : LREAL;
END_VAR

{external}
FUNCTION inlined_from_int : LINT
END_FUNCTION

{external}
FUNCTION inlined_from_dint : LINT
END_FUNCTION

{external}
FUNCTION inlined_negated_udint : LINT
END_FUNCTION

{external}
FUNCTION inlined_negated_byte : LINT
END_FUNCTION

{external}
FUNCTION inlined_not_byte : LINT
END_FUNCTION

{external}
FUNCTION inlined_wide : LREAL
END_FUNCTION

FUNCTION main : DINT
    printf('LINT := INT constant of WORD#40000: inlined %lld, stored %lld$N', inlined_from_int(), from_int);
    printf('LINT := DINT constant of UDINT#4294967295: inlined %lld, stored %lld$N', inlined_from_dint(), from_dint);
    printf('LINT := -UDINT#1: inlined %lld, stored %lld$N', inlined_negated_udint(), negated_udint);
    printf('LINT := -BYTE#1: inlined %lld, stored %lld$N', inlined_negated_byte(), negated_byte);
    printf('LINT := NOT BYTE#0: inlined %lld, stored %lld$N', inlined_not_byte(), not_byte);
    printf('LREAL := REAL constant 0.1: inlined %.17g, stored %.17g$N', inlined_wide(), wide);
END_FUNCTION
