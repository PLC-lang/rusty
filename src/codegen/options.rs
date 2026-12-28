//! The LLVM form of the compiler options.

use inkwell::{
    debug_info::DWARFEmissionKind,
    targets::{TargetMachine, TargetTriple},
};
use plc_options::{DebugLevel, OptimizationLevel, Target};

pub fn get_target_triple(target: &Target) -> TargetTriple {
    let triple = match target {
        Target::System => TargetMachine::get_default_triple(),
        Target::Param { triple, .. } => TargetTriple::create(triple),
    };
    TargetMachine::normalize_triple(&triple)
}

/// The passes of the IR pipeline.
pub(super) fn get_opt_params(level: OptimizationLevel) -> &'static str {
    match level {
        OptimizationLevel::None => "default<O0>",
        OptimizationLevel::Less => "default<O1>",
        OptimizationLevel::Default => "default<O2>",
        OptimizationLevel::Aggressive => "default<O3>",
    }
}

/// The backend (`TargetMachine`) level backing this optimization level. `None` keeps
/// the IR pipeline at O0 (see `get_opt_params`; no inlining, unrolling or other
/// debug-hostile IR transforms) but raises the codegen level to `Less` so the
/// machine pipeline runs; most importantly LLVM's stack coloring, which merges the
/// lifetime-bracketed call temporaries and keeps string-heavy POU frames bounded.
pub(super) fn get_codegen_level(level: OptimizationLevel) -> inkwell::OptimizationLevel {
    match level {
        OptimizationLevel::None | OptimizationLevel::Less => inkwell::OptimizationLevel::Less,
        OptimizationLevel::Default => inkwell::OptimizationLevel::Default,
        OptimizationLevel::Aggressive => inkwell::OptimizationLevel::Aggressive,
    }
}

pub(super) fn get_emission_kind(level: DebugLevel) -> DWARFEmissionKind {
    match level {
        DebugLevel::Full(_) | DebugLevel::VariablesOnly(_) => DWARFEmissionKind::Full,
        DebugLevel::None => DWARFEmissionKind::None,
    }
}
