//! Helpers for tests that annotate source code.

use plc_ast::{ast::CompilationUnit, provider::IdProvider};

use crate::{
    index::Index,
    resolver::{AnnotationMapImpl, StatementAnnotation, TypeAnnotator},
};

impl AnnotationMapImpl {
    pub fn annotations(&self) -> impl Iterator<Item = &StatementAnnotation> {
        self.type_map.values()
    }
}

pub fn annotate_with_ids(
    parse_result: &CompilationUnit,
    index: &mut Index,
    id_provider: IdProvider,
) -> AnnotationMapImpl {
    let (mut annotations, ..) = TypeAnnotator::visit_unit(index, parse_result, id_provider);
    index.import(std::mem::take(&mut annotations.new_index));
    annotations
}

#[macro_export]
macro_rules! assert_type_and_hint {
    ($annotations:expr, $index:expr, $stmt:expr, $expected_type:expr, $expected_type_hint:expr) => {
        assert_eq!(
            (
                $crate::resolver::AnnotationMap::get_type($annotations, $stmt, $index),
                $crate::resolver::AnnotationMap::get_type_hint($annotations, $stmt, $index),
            ),
            ($index.get_type($expected_type).ok(), $expected_type_hint.and_then(|n| $index.get_type(n).ok()))
        );
    };
}
