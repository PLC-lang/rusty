// RUN: %COMPILE %s && %RUN | %CHECK %s
// A bound of a subrange that is a constant has the value of the base type of the subrange, so the range check
// functions get bounds that a DINT does not hold.

VAR_GLOBAL CONSTANT
    lowest : LINT := -4294967296;
    highest : LINT := 4294967296;
    highestUnsigned : ULINT := 4294967296;
END_VAR

FUNCTION CheckLRangeSigned : LINT
VAR_INPUT
    value, lower, upper : LINT;
END_VAR
    IF value < lower THEN
        CheckLRangeSigned := lower;
    ELSIF value > upper THEN
        CheckLRangeSigned := upper;
    ELSE
        CheckLRangeSigned := value;
    END_IF
END_FUNCTION

FUNCTION CheckLRangeUnsigned : ULINT
VAR_INPUT
    value, lower, upper : ULINT;
END_VAR
    IF value < lower THEN
        CheckLRangeUnsigned := lower;
    ELSIF value > upper THEN
        CheckLRangeUnsigned := upper;
    ELSE
        CheckLRangeUnsigned := value;
    END_IF
END_FUNCTION

FUNCTION main : DINT
VAR
    wide : LINT(lowest..highest);
    computed : LINT(0..highest + 1);
    wideUnsigned : ULINT(0..highestUnsigned);
END_VAR
    wide := 4294967290;
    computed := 4294967290;
    wideUnsigned := 4294967290;
    // CHECK: inside 4294967290 4294967290 4294967290
    printf('inside %lld %lld %llu$N', wide, computed, wideUnsigned);

    wide := 5000000000;
    computed := 5000000000;
    wideUnsigned := 5000000000;
    // CHECK-NEXT: above 4294967296 4294967297 4294967296
    printf('above %lld %lld %llu$N', wide, computed, wideUnsigned);

    wide := -5000000000;
    // CHECK-NEXT: below -4294967296
    printf('below %lld$N', wide);
END_FUNCTION
