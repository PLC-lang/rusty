//!
//! Pipeline participants allow for additional steps to happen during the build.
//! Such steps can be read only using the `PipelineParticipant` such as Validators
//! or Read Write using the `PipelineParticipantMut` such as lowering operations
//!

use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, RwLock},
};

use ast::provider::IdProvider;
use plc::{
    codegen::GeneratedModule,
    lowering::{calls::AggregateTypeLowerer, generics::GenericLowerer, polymorphism::PolymorphismLowerer},
    output::FormatOption,
    Target,
};
use plc_diagnostics::diagnostics::Diagnostic;
use plc_lowering::{
    array_lowering,
    control_statement::ControlStatementParticipant,
    destructor::Destructor,
    inheritance::InheritanceLowerer,
    initializer::{find_unresolved_instance_reads, Initializer},
    loops::LoopDesugarer,
    reference_to_return::ReferenceToReturnParticipant,
    retain::RetainParticipant,
};
use project::{object::Object, project::LibraryInformation};
use source_code::SourceContainer;

use crate::artifacts;

use super::{AnnotatedProject, AnnotatedUnit, GeneratedProject, IndexedProject, ParsedProject};

/// A Build particitpant for different steps in the pipeline
/// Implementors can decide parse the Ast and project information
/// to do actions like validation or logging
pub trait PipelineParticipant: Sync + Send {
    /// Implement this to access the project before it gets indexed
    /// This happens directly after parsing
    fn pre_index(&mut self, _parsed_project: &ParsedProject) {}
    /// Implement this to access the project after it got indexed
    /// This happens directly after the index returns
    fn post_index(&self, _indexed_project: &IndexedProject) {}
    /// Implement this to access the project before it gets annotated
    /// This happens after indexing
    fn pre_annotate(&self, _indexed_project: &IndexedProject) {}
    /// Implement this to access the project after it got annotated
    /// This happens directly after annotations
    fn post_annotate(&self, _annotated_project: &AnnotatedProject) {}
    /// Implement this to access the project before it gets generated
    /// This happens after annotation
    fn pre_generate(&mut self, _annotated_project: &AnnotatedProject) -> Result<(), Diagnostic> {
        Ok(())
    }
    /// Implement this to get access to the module generation section of the codegen
    /// This is useful if generating multiple modules to hook into single module generation
    fn generate(&self, _generated_module: &GeneratedModule) -> Result<(), Diagnostic> {
        Ok(())
    }
    /// Implement this to access the project after it got generated
    /// This happens after codegen
    fn post_generate(&self) -> Result<(), Diagnostic> {
        Ok(())
    }
}

/// A Mutating Build particitpant for different steps in the pipeline
/// Implementors can decide to modify the AST, project and generated code,
/// for example for de-sugaring/lowering/pre-processing the AST
/// If a previous step is being modified, such as the AST or index,
/// the caller is responsible for calling the previous steps
pub trait PipelineParticipantMut {
    /// Implement this to access the project before it gets indexed
    /// This happens directly after parsing
    fn pre_index(&mut self, parsed_project: ParsedProject) -> ParsedProject {
        parsed_project
    }
    /// Implement this to access the project after it got indexed
    /// This happens directly after the index returns
    fn post_index(&mut self, indexed_project: IndexedProject) -> IndexedProject {
        indexed_project
    }
    /// Implement this to access the project before it gets annotated
    /// This happens directly after the constants are evaluated
    fn pre_annotate(&mut self, indexed_project: IndexedProject) -> IndexedProject {
        indexed_project
    }
    /// Implement this to access the project after it got annotated
    /// This happens directly after annotations
    fn post_annotate(&mut self, annotated_project: AnnotatedProject) -> AnnotatedProject {
        annotated_project
    }

    /// Returns any diagnostics accumulated during this participant's pipeline stages.
    /// The default implementation returns an empty vec.
    fn diagnostics(&mut self) -> Vec<Diagnostic> {
        Vec::new()
    }
}

pub struct CodegenParticipant<T: SourceContainer> {
    pub compile_options: crate::CompileOptions,
    pub link_options: crate::LinkOptions,
    pub target: Target,
    pub compile_dirs: HashMap<Target, PathBuf>,
    /// Canonical root of the project, resolved once before the first unit is generated.
    pub root: PathBuf,
    pub objects: Arc<RwLock<GeneratedProject>>,
    pub libraries: Vec<LibraryInformation<T>>,
}

impl<T: SourceContainer> CodegenParticipant<T> {
    /// Ensures the directores for the various targets have been created
    fn ensure_compile_dirs(&mut self) -> Result<(), Diagnostic> {
        let compile_directory = self.compile_options.build_location.clone().unwrap_or_else(|| {
            let tempdir = tempfile::tempdir().expect("Could not create tempdir");
            tempdir.keep()
        });
        let dir = self.target.append_to(&compile_directory);
        fs::create_dir_all(&dir)?;
        self.compile_dirs.insert(self.target.clone(), dir);
        Ok(())
    }

    /// Resolves the root that the keys of the units inside the project are relative to.
    /// The unit locations are canonical, so the root has to be canonical as well for the
    /// comparison in `unit_key` to hold.
    fn resolve_root(&mut self) -> Result<(), Diagnostic> {
        let root = match self.compile_options.root.clone() {
            Some(root) => root,
            None => env::current_dir()?,
        };
        self.root = fs::canonicalize(&root).unwrap_or(root);
        Ok(())
    }

    /// Identifies a compiled unit for the naming of its artifact. Units inside the project
    /// are identified by their path relative to the project, so that the name of the
    /// artifact does not change with the location of the project.
    fn unit_key(&self, unit_location: &Path) -> Result<PathBuf, Diagnostic> {
        let unit_location = if unit_location.exists() {
            fs::canonicalize(unit_location)?
        } else {
            unit_location.to_path_buf()
        };

        match unit_location.strip_prefix(&self.root) {
            Ok(relative) => Ok(relative.to_path_buf()),
            Err(_) => Ok(unit_location),
        }
    }
}

impl<T: SourceContainer + Send> PipelineParticipant for CodegenParticipant<T> {
    fn pre_generate(&mut self, _annotated_project: &AnnotatedProject) -> Result<(), Diagnostic> {
        self.ensure_compile_dirs()?;
        self.resolve_root()?;
        Ok(())
    }

    fn generate(&self, module: &GeneratedModule) -> Result<(), Diagnostic> {
        let unit_key = self.unit_key(module.get_unit_location())?;
        let extension = match self.compile_options.output_format {
            FormatOption::IR => "ll",
            FormatOption::Bitcode => "bc",
            _ => "o",
        };
        let output_name = artifacts::file_name(&unit_key, extension);

        let target = &self.target;
        let compile_directory = self.compile_dirs.get(target).expect("Required dir");
        let object = module
            .persist(
                Some(compile_directory),
                &output_name,
                self.compile_options.output_format,
                self.compile_options.relocation_preference,
                target,
                self.compile_options.optimization,
            )
            .map(Into::into)
            .map(|it: Object| it.with_target(target))?;
        self.objects.write().expect("Failed to aquire read write lock").objects.push(object);
        Ok(())
    }

    fn post_generate(&self) -> Result<(), Diagnostic> {
        let output_name = &self.compile_options.output;

        let _objects = self.objects.read().expect("Failed to aquire read lock for objects").link(
            &[], //Original project objects embedded in participant
            self.link_options.build_location.as_deref(),
            self.link_options.lib_location.as_deref(),
            output_name,
            self.link_options.clone(),
        )?;
        if let Some(lib_location) = &self.link_options.lib_location {
            for library in self.libraries.iter().filter(|it| it.should_copy()).map(|it| it.get_compiled_lib())
            {
                for obj in library.get_objects() {
                    let path = obj.get_path();
                    if let Some(name) = path.file_name() {
                        std::fs::copy(path, lib_location.join(name))?;
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct InitParticipant {
    id_provider: IdProvider,
    generate_externals: bool,
    diagnostics: Vec<Diagnostic>,
}

impl InitParticipant {
    pub fn new(id_provider: IdProvider, generate_externals: bool) -> Self {
        Self { id_provider, generate_externals, diagnostics: Vec::new() }
    }
}

impl PipelineParticipantMut for InitParticipant {
    fn post_annotate(&mut self, annotated_project: AnnotatedProject) -> AnnotatedProject {
        // Create the init and exit lowerers
        let AnnotatedProject { units, index, .. } = annotated_project;
        let mut resulting_units = vec![];
        let index = Rc::new(index);
        let destructor = Destructor::new(self.id_provider.clone(), index.clone(), self.generate_externals);
        for unit in units {
            let initializer = Initializer::new(self.id_provider.clone(), self.generate_externals);
            let unit = initializer.apply_initialization(unit.unit, index.clone());
            let unit = destructor.apply_destruction(unit);
            resulting_units.push(unit);
        }
        // Append new units, constructors and destructors to the ast and re-index
        let project = ParsedProject { units: resulting_units };
        let project = project.index(self.id_provider.clone()).annotate(self.id_provider.clone());

        // Report the reads of an instance that its constructor cannot resolve
        for unit in &project.units {
            let reads = find_unresolved_instance_reads(unit.get_unit(), &project.index, &project.annotations);
            self.diagnostics.extend(reads);
        }

        project
    }

    fn diagnostics(&mut self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.diagnostics)
    }
}

pub struct ArrayLowerer {
    id_provider: IdProvider,
}

impl ArrayLowerer {
    pub fn new(id_provider: IdProvider) -> Self {
        Self { id_provider }
    }
}

impl PipelineParticipantMut for ArrayLowerer {
    fn post_index(&mut self, indexed_project: IndexedProject) -> IndexedProject {
        let IndexedProject { mut project, index, _unresolvables } = indexed_project;

        // The constant evaluator folds `[(CONST)(value)]` only as a multiplied statement
        let mut changed = false;
        for unit in &mut project.units {
            changed |= array_lowering::rewrite_const_multiplied_instance_initializers(unit, &index);
        }

        if changed {
            project.index(self.id_provider.clone())
        } else {
            IndexedProject { project, index, _unresolvables }
        }
    }

    fn post_annotate(&mut self, annotated_project: AnnotatedProject) -> AnnotatedProject {
        let AnnotatedProject { mut units, index, .. } = annotated_project;
        let mut lowered = false;
        for unit in &mut units {
            lowered |= array_lowering::lower_literal_arrays(&mut unit.unit, &index, &mut self.id_provider);
        }
        // Re-index since we modified the AST (new statements, possible new alloca variables)
        let project =
            ParsedProject { units: units.into_iter().map(|AnnotatedUnit { unit, .. }| unit).collect() };
        let project = project.index(self.id_provider.clone()).annotate(self.id_provider.clone());

        // An element assigned on its own binds by the type of the array, which can be a variable of a
        // base POU that needs the base qualifier
        if lowered {
            InheritanceLowerer::new(self.id_provider.clone()).post_annotate(project)
        } else {
            project
        }
    }
}

impl PipelineParticipantMut for InheritanceLowerer {
    fn pre_index(&mut self, parsed_project: ParsedProject) -> ParsedProject {
        let ParsedProject { mut units } = parsed_project;
        units.iter_mut().for_each(|unit| self.visit_unit(unit));
        ParsedProject { units }
    }

    fn post_annotate(&mut self, annotated_project: AnnotatedProject) -> AnnotatedProject {
        let AnnotatedProject { mut units, index, annotations, diagnostics } = annotated_project;
        self.annotations = Some(Box::new(annotations));
        self.index = Some(index);
        units.iter_mut().for_each(|unit| self.visit_unit(&mut unit.unit));
        let index = self.index.take().expect("Index should be present");
        // re-resolve
        let mut project = IndexedProject {
            project: ParsedProject {
                units: units.into_iter().map(|AnnotatedUnit { unit, .. }| unit).collect(),
            },
            index,
            _unresolvables: vec![],
        }
        .annotate(self.provider());
        project.diagnostics = diagnostics;
        project
    }
}

impl PipelineParticipantMut for AggregateTypeLowerer {
    fn post_annotate(&mut self, annotated_project: AnnotatedProject) -> AnnotatedProject {
        let AnnotatedProject { units, index, annotations, diagnostics } = annotated_project;
        self.index = Some(index);
        self.annotation = Some(Box::new(annotations));

        let units = units
            .into_iter()
            .map(|AnnotatedUnit { mut unit, .. }| {
                self.visit_unit(&mut unit);
                unit
            })
            .collect();

        // Re-index from modified units so the index reflects POU signature
        // changes (e.g. aggregate returns converted to VAR_IN_OUT parameters).
        let project = ParsedProject { units };
        let mut project = project.index(self.id_provider.clone()).annotate(self.id_provider.clone());
        project.diagnostics = diagnostics;
        project
    }
}

impl PipelineParticipantMut for GenericLowerer {
    fn post_annotate(&mut self, annotated_project: AnnotatedProject) -> AnnotatedProject {
        let AnnotatedProject { units, mut index, mut annotations, diagnostics } = annotated_project;
        let mut units = units;
        loop {
            self.index = Some(index);
            self.annotation = Some(Box::new(annotations));
            let mut unit_asts = units.into_iter().map(|AnnotatedUnit { unit, .. }| unit).collect::<Vec<_>>();

            let changed = self.lower(&mut unit_asts);
            self.index = None;
            self.annotation = None;

            // Re-index and re-annotate so materialized monomorph POUs become resolvable and the
            // rewritten calls bind to them. Loop for nested generics until a pass changes nothing.
            let project = ParsedProject { units: unit_asts }
                .index(self.id_provider.clone())
                .annotate(self.id_provider.clone());
            let AnnotatedProject {
                units: next_units, index: next_index, annotations: next_annotations, ..
            } = project;
            units = next_units;
            index = next_index;
            annotations = next_annotations;

            if !changed {
                break;
            }
        }
        AnnotatedProject { units, index, annotations, diagnostics }
    }

    fn diagnostics(&mut self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.diagnostics)
    }
}

impl PipelineParticipantMut for PolymorphismLowerer {
    fn post_index(&mut self, indexed_project: IndexedProject) -> IndexedProject {
        let IndexedProject { mut project, index, .. } = indexed_project;

        self.table(&index, &mut project.units);

        project.index(self.ids.clone())
    }

    fn post_annotate(&mut self, annotated_project: AnnotatedProject) -> AnnotatedProject {
        let AnnotatedProject { units, index, annotations, diagnostics } = annotated_project;
        let mut units: Vec<_> = units.into_iter().map(|AnnotatedUnit { unit, .. }| unit).collect();

        let new_diagnostics = self.dispatch(index, annotations.annotation_map, &mut units);
        self.stash_diagnostics(new_diagnostics);
        let project = ParsedProject { units };

        // Dispatch lowering may inject new types (e.g. `__FATPOINTER` and itables for interface
        // dispatch) into the compilation units' `user_types`. Re-indexing from the units ensures
        // these types are present in the index for the subsequent re-annotation.
        let mut project = project.index(self.ids.clone()).annotate(self.ids.clone());
        project.diagnostics = diagnostics;
        project
    }

    fn diagnostics(&mut self) -> Vec<Diagnostic> {
        self.take_diagnostics()
    }
}

impl PipelineParticipantMut for RetainParticipant {
    fn post_index(&mut self, indexed_project: IndexedProject) -> IndexedProject {
        let IndexedProject { mut project, index, .. } = indexed_project;
        self.lower_retain(&mut project.units, index);

        // Re-index
        project.index(self.ids.clone())
    }
}

/// Transpiles each CFC document post-index via [`plc_cfc::transpile_file`],
/// swapping the parse step's interface-only unit for the full one; see the
/// [`plc_cfc`] crate for the pipeline.
pub struct CfcParticipant {
    ids: IdProvider,
    sources: Vec<source_code::SourceCode>,
    diagnostics: Vec<Diagnostic>,
}

impl CfcParticipant {
    pub fn new(ids: IdProvider, sources: Vec<source_code::SourceCode>) -> Self {
        Self { ids, sources, diagnostics: Vec::new() }
    }
}

impl PipelineParticipantMut for CfcParticipant {
    fn post_index(&mut self, mut indexed_project: IndexedProject) -> IndexedProject {
        // Every non-CFC build: nothing to lower, keep the index.
        if self.sources.is_empty() {
            return indexed_project;
        }

        let mut files = std::collections::HashSet::new();
        for source in &self.sources {
            // Transpile the document's network against the index.
            let (unit, diagnostics) =
                match plc_cfc::transpile_file(source, &indexed_project.index, self.ids.clone()) {
                    Ok(transpiled) => transpiled,
                    // A malformed document already aborted the parse step.
                    Err(diagnostic) => {
                        self.diagnostics.push(diagnostic);
                        continue;
                    }
                };

            // Stash the diagnostics; they are collected after annotation.
            self.diagnostics.extend(diagnostics);

            // Swap the full unit in for the parse step's interface-only one.
            if let Some(interface_only) =
                indexed_project.project.units.iter_mut().find(|opt| opt.file == unit.file)
            {
                files.insert(unit.file);
                *interface_only = unit;
            }
        }

        // Re-index so the transpiled bodies and their temporaries reach annotation.
        let mut indexed = indexed_project.project.index(self.ids.clone());

        // Infer generic-typed temporaries to a fixed point: each round patches
        // what the annotator resolved, in the units and the index alike, so the
        // next round's annotation sees it. Chains of generic calls resolve one
        // link per round; the common no-generics case exits after one cheap scan.
        loop {
            let IndexedProject { project, index, .. } = &mut indexed;

            let mut patched = false;
            for unit in project.units.iter_mut().filter(|unit| files.contains(&unit.file)) {
                patched |= plc_cfc::infer_temporary_types(unit, index, self.ids.clone());
            }

            if !patched {
                break;
            }
        }

        // Report the temporaries no round could resolve.
        for unit in indexed.project.units.iter().filter(|unit| files.contains(&unit.file)) {
            self.diagnostics.extend(plc_cfc::unresolved_temporaries(unit, &indexed.index));
        }

        indexed
    }

    fn diagnostics(&mut self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.diagnostics)
    }
}

impl PipelineParticipantMut for ControlStatementParticipant {
    fn pre_index(&mut self, parsed_project: ParsedProject) -> ParsedProject {
        let ParsedProject { mut units } = parsed_project;
        self.lower_control_statements(&mut units);

        ParsedProject { units }
    }
}

impl PipelineParticipantMut for LoopDesugarer {
    fn pre_index(&mut self, parsed_project: ParsedProject) -> ParsedProject {
        let ParsedProject { mut units } = parsed_project;
        self.desugar(&mut units);

        ParsedProject { units }
    }
}

impl PipelineParticipantMut for ReferenceToReturnParticipant {
    fn pre_index(&mut self, parsed_project: ParsedProject) -> ParsedProject {
        let ParsedProject { mut units } = parsed_project;
        self.gather_context(&mut units, None);
        ParsedProject { units }
    }

    fn post_annotate(&mut self, annotated_project: AnnotatedProject) -> AnnotatedProject {
        let AnnotatedProject { units, index, annotations, .. } = annotated_project;
        let mut units: Vec<_> = units.into_iter().map(|AnnotatedUnit { unit, .. }| unit).collect();

        self.lower_reference_to_return(&mut units, index, annotations);

        let project = ParsedProject { units };

        project.index(self.ids.clone()).annotate(self.ids.clone())
    }
}
