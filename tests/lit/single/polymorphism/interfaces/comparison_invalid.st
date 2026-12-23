// RUN: not %COMPILE --error-format clang %s 2>&1 | %CHECK --implicit-check-not='{{.*}}__FATPOINTER{{.*}}' --implicit-check-not='E073' %s
// Scenario: an interface is compared only with `=` and `<>`, and only with an interface of the same
// type or with 0. Child, parent and unrelated interfaces, instances, addresses, other values and the
// ordering operators are rejected with the interface names, also in a condition.

INTERFACE IA
    METHOD foo : DINT
    END_METHOD
END_INTERFACE

INTERFACE IB EXTENDS IA
    METHOD bar : DINT
    END_METHOD
END_INTERFACE

INTERFACE IC
    METHOD baz : DINT
    END_METHOD
END_INTERFACE

FUNCTION_BLOCK FbA IMPLEMENTS IB, IC
    METHOD foo : DINT
    END_METHOD
    METHOD bar : DINT
    END_METHOD
    METHOD baz : DINT
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        instance : FbA;
        refIA, otherIA : IA;
        refIB : IB;
        refIC : IC;
        value : DINT;
        result : BOOL;
    END_VAR

    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'IA' cannot be compared with 'IB'; an interface can only be compared with an interface of the same type or with 0
    result := refIA = refIB;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'IB' cannot be compared with 'IA'; an interface can only be compared with an interface of the same type or with 0
    result := refIB <> refIA;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'IA' cannot be compared with 'IC'; an interface can only be compared with an interface of the same type or with 0
    result := refIA = refIC;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'IA' cannot be compared with 'FbA'; an interface can only be compared with an interface of the same type or with 0
    result := refIA = instance;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'FbA' cannot be compared with 'IA'; an interface can only be compared with an interface of the same type or with 0
    result := instance = refIA;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'IA' cannot be compared with 'LWORD'; an interface can only be compared with an interface of the same type or with 0
    result := refIA = ADR(instance);
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'IA' cannot be compared with 'DINT'; an interface can only be compared with an interface of the same type or with 0
    result := refIA = value;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'IA' cannot be compared with 'DINT'; an interface can only be compared with an interface of the same type or with 0
    result := refIA = 1;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: operator `<` is not defined for interfaces; use `=` or `<>`
    result := refIA < otherIA;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: operator `>=` is not defined for interfaces; use `=` or `<>`
    result := refIA >= otherIA;
    // CHECK: {{.*}}comparison_invalid.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}error[E167]: Invalid comparison: 'IA' cannot be compared with 'IB'; an interface can only be compared with an interface of the same type or with 0
    IF refIA = refIB THEN
        result := TRUE;
    END_IF
END_FUNCTION
