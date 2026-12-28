//! Helpers for tests that validate source code.

use plc_diagnostics::{diagnostician::Diagnostician, diagnostics::Diagnostic, reporter::DiagnosticReporter};
use plc_index::GlobalContext;
use plc_lowering::loops::LoopDesugarer;
use plc_source::SourceCode;

use crate::{
    index::test_utils::index_with_diagnostics,
    lowering::test_utils::lower_generics_single_unit,
    resolver::{const_evaluator::evaluate_constants, TypeAnnotator},
    validation::Validator,
};

pub fn parse_and_validate_buffered(src: &str) -> String {
    let diagnostics = parse_and_validate(src);
    let mut reporter = Diagnostician::buffered();

    reporter.register_file("<internal>".to_string(), src.to_string());
    reporter.handle(&diagnostics);

    reporter
        .buffer()
        .expect("This should be unreachable, otherwise somethings wrong with the buffered codespan reporter")
}

pub fn parse_and_validate(src: &str) -> Vec<Diagnostic> {
    let src = SourceCode::from(src);

    let mut ctxt = GlobalContext::new();
    ctxt.insert(&src, None).unwrap();

    let (mut unit, index, mut diagnostics) = index_with_diagnostics(src, ctxt.provider());

    // Desugar loops as the pipeline does before annotation, so validation sees the lowered loops.
    LoopDesugarer::new(ctxt.provider()).desugar(std::slice::from_mut(&mut unit));

    let (mut index, ..) = evaluate_constants(index);
    let (mut annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, ctxt.provider());
    index.import(std::mem::take(&mut annotations.new_index));

    // Generic resolution runs as a lowering phase (mirroring the compiler); validation runs after
    // it, so E062 generic-nature violations are surfaced here.
    let (index, annotations, generic_diagnostics) =
        lower_generics_single_unit(&mut unit, index, annotations, ctxt.provider());
    diagnostics.extend(generic_diagnostics);

    let mut validator = Validator::new(&ctxt);
    validator.perform_global_validation(&index);
    validator.visit_unit(&annotations, &index, &unit);
    diagnostics.extend(validator.diagnostics());
    diagnostics
}
