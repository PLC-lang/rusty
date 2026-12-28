//! Helpers for tests that generate code.

use std::{
    path::{Path, PathBuf},
    str::FromStr,
};

use plc_ast::provider::IdProvider;
use plc_diagnostics::{diagnostician::Diagnostician, diagnostics::Diagnostic, reporter::DiagnosticReporter};
use plc_options::{DebugLevel, Target};
use plc_source::{Compilable, SourceCode};

use crate::{CodegenContext, GeneratedModule};
use plc_index::index::{test_utils::index_with_diagnostics, Index};
use plc_lowering::test_utils::{annotate_and_lower_with_ids, index_and_lower};
use plc_resolver::{const_evaluator::evaluate_constants, AnnotationMapImpl, AstAnnotations, TypeAnnotator};

pub fn codegen_without_unwrap(src: &str) -> Result<String, String> {
    codegen_debug_without_unwrap(src, DebugLevel::None)
}

pub fn codegen_debug_without_unwrap(src: &str, debug_level: DebugLevel) -> Result<String, String> {
    codegen_debug_without_unwrap_with_build_info(src, debug_level, None)
}

/// Same as [`codegen_debug_without_unwrap`] but lets the caller inject a
/// fixed `build_info` string into the produced module. Use this when you
/// need to assert on the `!llvm.ident` emission; everywhere else pass
/// `None` (via the simpler entry points) so the produced IR stays
/// deterministic across test runs.
pub fn codegen_debug_without_unwrap_with_build_info(
    src: &str,
    debug_level: DebugLevel,
    build_info: Option<&str>,
) -> Result<String, String> {
    let mut reporter = Diagnostician::buffered();
    reporter.register_file("<internal>".to_string(), src.to_string());
    let mut id_provider = IdProvider::default();
    let (unit, index, diagnostics) = index_and_lower(src, id_provider.clone());
    reporter.handle(&diagnostics);

    let (annotations, index, annotated_units) = annotate_and_lower_with_ids(unit, index, id_provider.clone());

    let annotations = AstAnnotations::new(annotations, id_provider.next_id());

    let (unit, dependencies, literals) = annotated_units;
    let context = CodegenContext::create();
    let path = PathBuf::from_str("src").ok();
    let mut code_generator = crate::CodeGen::new(
        &context,
        path.as_deref(),
        unit.file,
        plc_options::OptimizationLevel::None,
        debug_level,
        &[],
        None,
        &Target::System,
        build_info,
    );
    let llvm_index = code_generator
        .generate_llvm_index(&context, &annotations, &literals, &dependencies, &index, false)
        .map_err(|err| {
            reporter.handle(&[err.into()]);
            reporter.buffer().unwrap()
        })?;

    code_generator
        .generate(&context, &unit, &annotations, &index, llvm_index, false)
        .map(|module| module.persist_to_string())
        .map_err(|err| {
            reporter.handle(&[err.into()]);
            reporter.buffer().unwrap()
        })
}

pub fn codegen_with_debug(src: &str) -> String {
    codegen_debug_without_unwrap(src, DebugLevel::Full(plc_options::DEFAULT_DWARF_VERSION)).unwrap()
}

pub fn codegen(src: &str) -> String {
    codegen_without_unwrap(src).map_err(|it| panic!("{it}")).unwrap()
}

fn codegen_into_modules_with_options<'ink, T: Compilable>(
    context: &'ink CodegenContext,
    sources: T,
    root: Option<&Path>,
    debug_level: DebugLevel,
    debug_prefix_maps: &[(PathBuf, PathBuf)],
    debug_compilation_dir: Option<&Path>,
) -> Result<Vec<GeneratedModule<'ink>>, Diagnostic>
where
    SourceCode: From<<T as Compilable>::T>,
{
    let mut id_provider = IdProvider::default();
    let mut units = vec![];
    let mut index = Index::default();
    sources
        .containers()
        .into_iter()
        .map(|source| index_with_diagnostics(source, id_provider.clone()))
        .for_each(|(unit, idx, ..)| {
            units.push(unit);
            index.import(idx);
        });
    let (mut index, ..) = evaluate_constants(index);
    let mut all_annotations = AnnotationMapImpl::default();
    let units = units
        .into_iter()
        .map(|unit| {
            let (mut annotation, dependencies, literals) =
                TypeAnnotator::visit_unit(&index, &unit, id_provider.clone());
            index.import(std::mem::take(&mut annotation.new_index));
            all_annotations.import(annotation);
            (unit, dependencies, literals)
        })
        .collect::<Vec<_>>();

    let default_root = PathBuf::from_str("src").ok();
    let annotations = AstAnnotations::new(all_annotations, id_provider.next_id());
    units
        .into_iter()
        .map(|(unit, dependencies, literals)| {
            let mut code_generator = crate::CodeGen::new(
                context,
                root.or(default_root.as_deref()),
                unit.file,
                plc_options::OptimizationLevel::None,
                debug_level,
                debug_prefix_maps,
                debug_compilation_dir,
                &Target::System,
                None, // build_info: deterministic IR for tests
            );
            let llvm_index = code_generator.generate_llvm_index(
                context,
                &annotations,
                &literals,
                &dependencies,
                &index,
                false,
            )?;

            code_generator
                .generate(context, &unit, &annotations, &index, llvm_index, false)
                .map_err(Diagnostic::from)
        })
        .collect::<Result<Vec<_>, Diagnostic>>()
}

pub fn codegen_multi<T: Compilable>(sources: T, debug_level: DebugLevel) -> Vec<String>
where
    SourceCode: From<<T as Compilable>::T>,
{
    codegen_multi_with_options(sources, None, debug_level, &[], None)
}

pub fn codegen_multi_with_options<T: Compilable>(
    sources: T,
    root: Option<&Path>,
    debug_level: DebugLevel,
    debug_prefix_maps: &[(PathBuf, PathBuf)],
    debug_compilation_dir: Option<&Path>,
) -> Vec<String>
where
    SourceCode: From<<T as Compilable>::T>,
{
    let context = CodegenContext::create();
    codegen_into_modules_with_options(
        &context,
        sources,
        root,
        debug_level,
        debug_prefix_maps,
        debug_compilation_dir,
    )
    .unwrap()
    .into_iter()
    .map(|module| module.persist_to_string())
    .collect()
}

pub fn generate_with_empty_program(src: &str) -> String {
    let source = format!("{} {}", "PROGRAM main END_PROGRAM", src);
    codegen(source.as_str())
}
