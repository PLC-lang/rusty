use std::hash::Hash;
use std::marker::PhantomData;

use itertools::Itertools;

use plc_ast::ast::PouType;
use plc_diagnostics::diagnostics::Diagnostic;
use plc_source::source_location::SourceLocation;

use crate::index::{FxIndexSet, InterfaceIndexEntry};
use crate::{
    index::{Index, VariableIndexEntry},
    typesystem::{DataType, DataTypeInformation, DataTypeInformationProvider, StructSource},
};

use super::Validators;

/// Validator to find and report all recursive data structures using Depth-first search (DFS)[1].
/// Such data structures consists of structs and function-blocks, for example the following code would be
/// flagged as a recursive data structure:
/// ```st
/// TYPE A : STRUCT
///     b : B;
/// END_STRUCT END_TYPE
///
/// TYPE B : STRUCT
///     a : A;
/// END_STRUCT END_TYPE
/// ```
/// Without a validator the compiler would panic because generating `A -> B -> A -> ...` is impossible as it
/// overflows the stack.
///
/// [1] https://en.wikipedia.org/wiki/Depth-first_search
#[derive(Default, Validators)]
pub struct RecursiveValidator {
    pub diagnostics: Vec<Diagnostic>,
}

impl RecursiveValidator {
    pub fn new() -> RecursiveValidator {
        RecursiveValidator { diagnostics: Vec::new() }
    }

    /// Entry point of finding and reporting all recursive data structures.
    pub fn validate(&mut self, index: &Index) {
        let mut detective = CycleInvestigator::<DataType>::new();
        self.diagnostics.extend(detective.investigate(index));

        let mut detective = CycleInvestigator::<InterfaceIndexEntry>::new();
        self.diagnostics.extend(detective.investigate(index));

        // Check for recursive type aliases
        self.validate_type_aliases(index);

        // Check for recursive array type aliases
        self.validate_array_type_cycles(index);

        // Check for subranges that are their own base type
        self.validate_subranges(index);
    }

    /// Validates that a subrange is not its own base type
    fn validate_subranges(&mut self, index: &Index) {
        for data_type in index.get_types().values() {
            let Some(cycle) = find_subrange_cycle(index, data_type) else { continue };

            let path = cycle.iter().map(|it| it.get_name()).join(" -> ");
            let diagnostic = Diagnostic::new(format!("Recursive subrange `{path}`"))
                .with_error_code("E121")
                .with_location(&data_type.location);
            let diagnostic = cycle[1..cycle.len() - 1]
                .iter()
                .fold(diagnostic, |diagnostic, it| diagnostic.with_secondary_location(&it.location));

            self.diagnostics.push(diagnostic);
        }
    }

    /// Validates that type aliases are not recursive
    fn validate_type_aliases(&mut self, index: &Index) {
        for data_type in index.get_types().values() {
            if let DataTypeInformation::Alias { referenced_type, .. } = data_type.get_type_information() {
                // If the referenced type exists but `find_effective_type` returns None,
                // it indicates a recursive type alias
                if index.find_effective_type(data_type).is_none()
                    && index.find_type(referenced_type).is_some()
                {
                    if let Some(cycle_path) = self.find_type_alias_cycle(index, data_type) {
                        let cycle_path_str = cycle_path.iter().map(|dt| dt.get_name()).join(" -> ");
                        // Exclude the last element since it's a duplicate of the first element in the cycle
                        let unique_ranges = cycle_path
                            .iter()
                            .take(cycle_path.len() - 1)
                            .map(|dt| dt.location.clone())
                            .collect::<Vec<_>>();

                        let diagnostic =
                            Diagnostic::new(format!("Recursive type alias `{}`", cycle_path_str))
                                .with_error_code("E121");

                        let diagnostic = if let Some(first) = unique_ranges.first() {
                            diagnostic.with_location(first)
                        } else {
                            diagnostic
                        };

                        let diagnostic = if unique_ranges.len() > 1 {
                            unique_ranges
                                .iter()
                                .skip(1)
                                .fold(diagnostic, |prev, location| prev.with_secondary_location(location))
                        } else {
                            diagnostic
                        };

                        self.diagnostics.push(diagnostic);
                    }
                }
            }
        }
    }

    /// Finds the cycle path for a recursive type alias
    fn find_type_alias_cycle<'a>(
        &self,
        index: &'a Index,
        start_type: &'a DataType,
    ) -> Option<Vec<&'a DataType>> {
        let mut path = Vec::new();
        let mut seen = FxIndexSet::default();

        let mut current = start_type;
        loop {
            if !seen.insert(current.get_name()) {
                // Found the cycle - extract the cycle part
                if let Some(cycle_start_idx) =
                    path.iter().position(|dt: &&DataType| dt.get_name() == current.get_name())
                {
                    let mut cycle = path[cycle_start_idx..].to_vec();
                    cycle.push(current); // Complete the cycle
                    return Some(cycle);
                }
                return None;
            }

            path.push(current);

            if let DataTypeInformation::Alias { referenced_type, .. } = current.get_type_information() {
                if let Some(next_type) = index.find_type(referenced_type) {
                    current = next_type;
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        None
    }

    /// Validates that array type aliases don't form cycles, e.g.
    /// `TYPE a : ARRAY[0..10] OF b; END_TYPE  TYPE b : ARRAY[0..10] OF a; END_TYPE`
    fn validate_array_type_cycles(&mut self, index: &Index) {
        let mut globally_visited = FxIndexSet::default();

        for data_type in index.get_types().values() {
            if !data_type.get_type_information().is_array() {
                continue;
            }

            let name = data_type.get_name();
            if globally_visited.contains(name) {
                continue;
            }

            // Follow inner_type_name links looking for a cycle
            let mut path: Vec<(&str, &DataType)> = Vec::new();
            let mut seen = FxIndexSet::default();
            let mut current = data_type;

            loop {
                let current_name = current.get_name();
                if !seen.insert(current_name.to_string()) {
                    // Found a cycle — extract it
                    if let Some(start) = path.iter().position(|(n, _)| *n == current_name) {
                        let cycle_nodes: Vec<&DataType> = path[start..].iter().map(|(_, dt)| *dt).collect();

                        let error = cycle_nodes
                            .iter()
                            .map(|dt| dt.get_name())
                            .chain(std::iter::once(current_name))
                            .join(" -> ");

                        let mut diagnostic =
                            Diagnostic::new(format!("Recursive data structure `{error}` has infinite size"))
                                .with_error_code("E029");

                        if let Some(first) = cycle_nodes.first() {
                            diagnostic = diagnostic.with_location(&first.location);
                        }
                        for dt in cycle_nodes.iter().skip(1) {
                            diagnostic = diagnostic.with_secondary_location(&dt.location);
                        }

                        self.diagnostics.push(diagnostic);
                    }
                    break;
                }

                path.push((current_name, current));
                globally_visited.insert(current_name.to_string());

                // Follow the inner type of the array
                let Some(inner_name) = current.get_type_information().get_inner_array_type_name() else {
                    break;
                };

                let inner_type = index.get_effective_type_or_void_by_name(inner_name);
                if !inner_type.get_type_information().is_array() {
                    break;
                }

                current = inner_type;
            }
        }
    }
}

/// Returns the subranges from `start` back to `start` if it is its own base type, directly or through other
/// subranges
fn find_subrange_cycle<'a>(index: &'a Index, start: &'a DataType) -> Option<Vec<&'a DataType>> {
    let mut path = vec![start];
    loop {
        let DataTypeInformation::SubRange { referenced_type, .. } = path.last()?.get_type_information()
        else {
            return None;
        };
        let base_type = index.find_effective_type_by_name(referenced_type)?;
        let is_start = base_type.get_name() == start.get_name();
        if !is_start && path.iter().any(|it| it.get_name() == base_type.get_name()) {
            return None;
        }

        path.push(base_type);
        if is_start {
            return Some(path);
        }
    }
}

struct CycleInvestigator<T> {
    diagnostics: Vec<Diagnostic>,
    _marker: PhantomData<T>,
}

impl<T> CycleInvestigator<T> {
    fn new() -> Self {
        Self { diagnostics: vec![], _marker: PhantomData }
    }

    /// Returns the data type of `entry` distinguishing between two cases:
    /// 1. If the entry is any type but an array its datatype is returned (as usual)
    /// 2. If the entry is an array their inner type name is returned. For example calling the
    ///    [`index::VariableIndexEntry::get_type_name`] method on the following code snippet
    /// ```ST
    /// TYPE A : STRUCT
    ///     b : ARRAY[0..1] OF B;
    /// END_STRUCT END_TYPE
    /// ```
    /// would return `__A_b` as the datatype for `b` whereas it should have been `B`, i.e. their inner type
    /// name. This is important for the `dfs` method as it otherwise wouldn't correctly recognize cycles since
    /// it operate on these "normalized" type names.
    #[inline(always)]
    fn get_type<'idx>(&self, index: &'idx Index, entry: &'idx VariableIndexEntry) -> &'idx DataType {
        let name = entry.get_type_name();
        let dt = index.get_effective_type_or_void_by_name(name);

        if dt.is_array() {
            dt.get_type_information()
                .get_inner_array_type_name()
                .map(|it| index.get_effective_type_or_void_by_name(it))
                .unwrap_or(dt)
        } else {
            dt
        }
    }
}

trait CycleDetector {
    type Item;

    /// Entry point for the cycle detection. Returns a diagnostic for each cycle detected during investigation.
    fn investigate(&mut self, index: &Index) -> Vec<Diagnostic>;

    /// Finds cycles for the given nodes.
    fn find_cycle<'idx>(
        &mut self,
        index: &'idx Index,
        nodes_all: &FxIndexSet<&'idx Self::Item>,
        nodes_visited: &mut FxIndexSet<&'idx Self::Item>,
    ) where
        Self::Item: Hash + Eq,
    {
        let mut path = FxIndexSet::default();

        for node in nodes_all {
            if !nodes_visited.contains(node) {
                self.dfs(index, &mut path, node, nodes_visited);
            }
        }
    }
    /// In DFS manner recursively visits a node and all its child nodes while simultaneously creating a path
    /// of it. Ends either by detecting a cycle, i.e. re-visting a node that is already present in our path,
    /// or by reaching a node with no further child nodes. In both cases the function goes back one recursion
    /// depth repeating itself for the remaining child nodes until all nodes have been visited. All detected
    /// cycles are added to the diagnostician.
    fn dfs<'idx>(
        &mut self,
        index: &'idx Index,
        path: &mut FxIndexSet<&'idx Self::Item>,
        node_curr: &'idx Self::Item,
        nodes_visited: &mut FxIndexSet<&'idx Self::Item>,
    );

    /// Generates and reports the minimal path of a cycle. Specifically `path` contains all nodes visited up
    /// until a cycle, e.g. `A -> B -> C -> B`. We are only interested in `B -> C -> B` as such this method
    /// finds the first occurence of `B` to create a vector slice of `B -> C -> B` for the diagnostician.
    fn report<'idx>(&mut self, node: &'idx Self::Item, path: &mut FxIndexSet<&'idx Self::Item>) -> Diagnostic
    where
        Self::Item: DataProvider,
        Self::Item: Hash + Eq,
    {
        let idx = path.get_index_of(node).expect("Node has to be in the IndexSet");

        let mut slice = path.iter().skip(idx).copied().collect::<Vec<_>>();
        let ranges = slice.iter().map(|node| node.get_location()).collect::<Vec<_>>();

        slice.push(node); // Append to get `B -> C -> B` instead of `B -> C` in the report
        let error = slice.iter().map(|it| it.get_name()).join(" -> ");
        let diagnostic =
            Diagnostic::new(format!("Recursive {} `{}` has infinite size", node.get_category_name(), error))
                .with_error_code("E029");

        let diagnostic =
            if let Some(first) = ranges.first() { diagnostic.with_location(first) } else { diagnostic };

        let diagnostic = if ranges.len() > 1 {
            ranges.iter().fold(diagnostic, |prev, it| prev.with_secondary_location(it))
        } else {
            diagnostic
        };

        diagnostic
    }
}

impl CycleDetector for CycleInvestigator<DataType> {
    type Item = DataType;

    fn investigate(&mut self, index: &Index) -> Vec<Diagnostic> {
        let mut nodes_all = FxIndexSet::default();
        let mut nodes_visited = FxIndexSet::default();

        // Structs (includes arrays defined in structs)
        nodes_all.extend(index.get_types().values().filter(|x| x.get_type_information().is_struct()));

        // Function Blocks
        nodes_all.extend(index.get_pou_types().values().filter(|x| {
            matches!(
                x.get_type_information(),
                DataTypeInformation::Struct { source: StructSource::Pou(PouType::FunctionBlock), .. }
            )
        }));

        self.find_cycle(index, &nodes_all, &mut nodes_visited);
        std::mem::take(&mut self.diagnostics)
    }

    fn dfs<'idx>(
        &mut self,
        index: &'idx Index,
        path: &mut FxIndexSet<&'idx Self::Item>,
        node_curr: &'idx Self::Item,
        nodes_visited: &mut FxIndexSet<&'idx Self::Item>,
    ) {
        nodes_visited.insert(node_curr);
        path.insert(node_curr);

        for node in
            node_curr.get_struct_members().iter().map(|x| self.get_type(index, x)).collect::<FxIndexSet<_>>()
        {
            if path.contains(node) {
                let diagnostic = self.report(node, path);
                self.diagnostics.push(diagnostic);
            } else if !nodes_visited.contains(node) {
                self.dfs(index, path, node, nodes_visited);
            }
        }
        path.pop();
    }
}

impl CycleDetector for CycleInvestigator<InterfaceIndexEntry> {
    type Item = InterfaceIndexEntry;

    fn investigate(&mut self, index: &Index) -> Vec<Diagnostic> {
        let mut nodes_all = FxIndexSet::default();
        let mut nodes_visited = FxIndexSet::default();

        nodes_all.extend(index.get_interfaces().values());

        self.find_cycle(index, &nodes_all, &mut nodes_visited);
        std::mem::take(&mut self.diagnostics)
    }

    fn dfs<'idx>(
        &mut self,
        index: &'idx Index,
        path: &mut FxIndexSet<&'idx Self::Item>,
        node_curr: &'idx Self::Item,
        nodes_visited: &mut FxIndexSet<&'idx Self::Item>,
    ) {
        nodes_visited.insert(node_curr);
        path.insert(node_curr);

        for node in node_curr
            .get_bases()
            .iter()
            .filter_map(|id| index.find_interface(&id.name))
            .collect::<FxIndexSet<_>>()
        {
            if path.contains(node) {
                let diagnostic = self.report(node, path);
                self.diagnostics.push(diagnostic);
            } else if !nodes_visited.contains(node) {
                self.dfs(index, path, node, nodes_visited);
            }
        }
        path.pop();
    }
}

trait DataProvider {
    fn get_location(&self) -> SourceLocation;
    fn get_name(&self) -> &str;
    fn get_category_name(&self) -> &str;
}

impl DataProvider for DataType {
    fn get_location(&self) -> SourceLocation {
        self.location.to_owned()
    }

    fn get_name(&self) -> &str {
        self.get_name()
    }

    fn get_category_name(&self) -> &str {
        "data structure"
    }
}

impl DataProvider for InterfaceIndexEntry {
    fn get_location(&self) -> SourceLocation {
        self.get_name_location().to_owned()
    }

    fn get_name(&self) -> &str {
        self.get_name()
    }

    fn get_category_name(&self) -> &str {
        "inheritance"
    }
}
