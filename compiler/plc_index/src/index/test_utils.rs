//! Helpers for tests that index source code.

use plc_ast::{
    ast::{pre_process, CompilationUnit, LinkageType},
    provider::IdProvider,
};
use plc_diagnostics::diagnostics::Diagnostic;
use plc_source::{source_location::SourceLocationFactory, SourceCode, SourceContainer};

use crate::{
    builtins,
    index::{self, Index},
    lexer, parser,
    typesystem::get_builtin_types,
};

/// The standard library functions that carry out date and time arithmetic, declared without
/// bodies for tests that exercise the operators
pub const DATE_TIME_ARITHMETIC_FUNCTIONS: &str = r#"
    FUNCTION ADD_TIME : TIME VAR_INPUT IN1 : TIME; IN2 : TIME; END_VAR END_FUNCTION
    FUNCTION ADD_TOD_TIME : TOD VAR_INPUT IN1 : TOD; IN2 : TIME; END_VAR END_FUNCTION
    FUNCTION ADD_DT_TIME : DT VAR_INPUT IN1 : DT; IN2 : TIME; END_VAR END_FUNCTION
    FUNCTION SUB_TIME : TIME VAR_INPUT IN1 : TIME; IN2 : TIME; END_VAR END_FUNCTION
    FUNCTION SUB_DATE_DATE : TIME VAR_INPUT IN1 : DATE; IN2 : DATE; END_VAR END_FUNCTION
    FUNCTION SUB_TOD_TIME : TOD VAR_INPUT IN1 : TOD; IN2 : TIME; END_VAR END_FUNCTION
    FUNCTION SUB_TOD_TOD : TIME VAR_INPUT IN1 : TOD; IN2 : TOD; END_VAR END_FUNCTION
    FUNCTION SUB_DT_TIME : DT VAR_INPUT IN1 : DT; IN2 : TIME; END_VAR END_FUNCTION
    FUNCTION SUB_DT_DT : TIME VAR_INPUT IN1 : DT; IN2 : DT; END_VAR END_FUNCTION

    FUNCTION ADD_LTIME : LTIME VAR_INPUT IN1 : LTIME; IN2 : LTIME; END_VAR END_FUNCTION
    FUNCTION ADD_LTOD_LTIME : LTOD VAR_INPUT IN1 : LTOD; IN2 : LTIME; END_VAR END_FUNCTION
    FUNCTION ADD_LDT_LTIME : LDT VAR_INPUT IN1 : LDT; IN2 : LTIME; END_VAR END_FUNCTION
    FUNCTION SUB_LTIME : LTIME VAR_INPUT IN1 : LTIME; IN2 : LTIME; END_VAR END_FUNCTION
    FUNCTION SUB_LDATE_LDATE : LTIME VAR_INPUT IN1 : LDATE; IN2 : LDATE; END_VAR END_FUNCTION
    FUNCTION SUB_LTOD_LTIME : LTOD VAR_INPUT IN1 : LTOD; IN2 : LTIME; END_VAR END_FUNCTION
    FUNCTION SUB_LTOD_LTOD : LTIME VAR_INPUT IN1 : LTOD; IN2 : LTOD; END_VAR END_FUNCTION
    FUNCTION SUB_LDT_LTIME : LDT VAR_INPUT IN1 : LDT; IN2 : LTIME; END_VAR END_FUNCTION
    FUNCTION SUB_LDT_LDT : LTIME VAR_INPUT IN1 : LDT; IN2 : LDT; END_VAR END_FUNCTION

    FUNCTION MUL_TIME__LINT : TIME VAR_INPUT IN1 : TIME; IN2 : LINT; END_VAR END_FUNCTION
    FUNCTION MUL_TIME__ULINT : TIME VAR_INPUT IN1 : TIME; IN2 : ULINT; END_VAR END_FUNCTION
    FUNCTION MUL_TIME__REAL : TIME VAR_INPUT IN1 : TIME; IN2 : REAL; END_VAR END_FUNCTION
    FUNCTION MUL_TIME__LREAL : TIME VAR_INPUT IN1 : TIME; IN2 : LREAL; END_VAR END_FUNCTION
    FUNCTION DIV_TIME__LINT : TIME VAR_INPUT IN1 : TIME; IN2 : LINT; END_VAR END_FUNCTION
    FUNCTION DIV_TIME__ULINT : TIME VAR_INPUT IN1 : TIME; IN2 : ULINT; END_VAR END_FUNCTION
    FUNCTION DIV_TIME__REAL : TIME VAR_INPUT IN1 : TIME; IN2 : REAL; END_VAR END_FUNCTION
    FUNCTION DIV_TIME__LREAL : TIME VAR_INPUT IN1 : TIME; IN2 : LREAL; END_VAR END_FUNCTION
    FUNCTION MUL_LTIME__LINT : LTIME VAR_INPUT IN1 : LTIME; IN2 : LINT; END_VAR END_FUNCTION
    FUNCTION MUL_LTIME__ULINT : LTIME VAR_INPUT IN1 : LTIME; IN2 : ULINT; END_VAR END_FUNCTION
    FUNCTION MUL_LTIME__REAL : LTIME VAR_INPUT IN1 : LTIME; IN2 : REAL; END_VAR END_FUNCTION
    FUNCTION MUL_LTIME__LREAL : LTIME VAR_INPUT IN1 : LTIME; IN2 : LREAL; END_VAR END_FUNCTION
    FUNCTION DIV_LTIME__LINT : LTIME VAR_INPUT IN1 : LTIME; IN2 : LINT; END_VAR END_FUNCTION
    FUNCTION DIV_LTIME__ULINT : LTIME VAR_INPUT IN1 : LTIME; IN2 : ULINT; END_VAR END_FUNCTION
    FUNCTION DIV_LTIME__REAL : LTIME VAR_INPUT IN1 : LTIME; IN2 : REAL; END_VAR END_FUNCTION
    FUNCTION DIV_LTIME__LREAL : LTIME VAR_INPUT IN1 : LTIME; IN2 : LREAL; END_VAR END_FUNCTION
"#;

pub fn index(src: &str) -> (CompilationUnit, Index) {
    let id_provider = IdProvider::default();
    let (unit, index, _) = index_with_diagnostics(src, id_provider);
    (unit, index)
}

pub fn index_with_ids<T: Into<SourceCode>>(src: T, id_provider: IdProvider) -> (CompilationUnit, Index) {
    let (unit, index, _) = index_with_diagnostics(src, id_provider);
    (unit, index)
}

pub fn index_with_diagnostics<T: Into<SourceCode>>(
    src: T,
    id_provider: IdProvider,
) -> (CompilationUnit, Index, Vec<Diagnostic>) {
    let source = src.into();
    let source_str = &source.source;
    let source_path = source.get_location_str();
    let mut index = Index::default();
    //Import builtins
    let builtins = builtins::parse_built_ins(id_provider.clone());

    index.import(index::indexer::index(&builtins));
    // import built-in types like INT, BOOL, etc.
    for data_type in get_builtin_types() {
        index.register_type(data_type);
    }

    let range_factory = SourceLocationFactory::for_source(&source);
    let (mut unit, diagnostics) = parser::parse(
        lexer::lex_with_ids(source_str, id_provider.clone(), range_factory),
        LinkageType::Internal,
        source_path,
    );

    pre_process(&mut unit, id_provider);
    index.import(index::indexer::index(&unit));
    (unit, index, diagnostics)
}

pub fn index_unit_with_id(unit: &CompilationUnit, id_provider: IdProvider) -> Index {
    let mut index = Index::default();
    //Import builtins
    let builtins = builtins::parse_built_ins(id_provider.clone());

    index.import(index::indexer::index(&builtins));
    // import built-in types like INT, BOOL, etc.
    for data_type in get_builtin_types() {
        index.register_type(data_type);
    }

    index.import(index::indexer::index(unit));
    index
}
