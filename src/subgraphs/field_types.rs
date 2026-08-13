use crate::wrapping::{ListWrapping, Wrapping};

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct FieldType {
    pub definition_name_id: StringId,
    pub wrapping: Wrapping,
}

impl FieldType {
    /// Compose two field types for input. The most required of the two is picked.
    pub(crate) fn compose_for_input(&self, other: &Self) -> Option<Self> {
        Some(if self.compose(other)? { *other } else { *self })
    }

    /// Compose two field types for output. The less required of the two is picked.
    pub(crate) fn compose_for_output(&self, other: &Self) -> Option<Self> {
        Some(if self.compose(other)? { *self } else { *other })
    }

    /// Returns whether `other` is nonnullable. This is enough to make a decision about which to
    /// pick. The function returns `None` whenever the two types mismatch to such extend that they
    /// can't be composed.
    fn compose(&self, other: &Self) -> Option<bool> {
        // This should be the most frequent path: the two types are identical.
        if self == other {
            return Some(true); // true or false doesn't matter, they're identical
        }

        if self.definition_name_id != other.definition_name_id {
            return None;
        }

        let mut self_wrappers = self.wrapping.list_wrappings();
        let mut other_wrappers = other.wrapping.list_wrappings();
        let mut zipped_wrappers = (&mut self_wrappers).zip(&mut other_wrappers).peekable();

        // Check that the inner requiredness matches if there are wrappers.
        if zipped_wrappers.peek().is_some()
            && (self.inner_is_required() != other.inner_is_required())
        {
            return None;
        }

        while let Some((self_wrapper, other_wrapper)) = zipped_wrappers.next() {
            if zipped_wrappers.peek().is_none() {
                // The wrappers should have the same level of nesting.
                if self_wrappers.next().is_some() || other_wrappers.next().is_some() {
                    return None;
                }

                // We reached the outermost list wrappers: return which is required.
                return Some(matches!(other_wrapper, ListWrapping::ListNonNull));
            }

            // Inner list wrappers do not match in nullability.
            if self_wrapper != other_wrapper {
                return None;
            }
        }

        Some(other.is_required())
    }

    pub(crate) fn display<'a>(&'a self, subgraphs: &'a Subgraphs) -> impl std::fmt::Display + 'a {
        struct FieldTypeDisplay<'a>(&'a FieldType, &'a Subgraphs);

        impl std::fmt::Display for FieldTypeDisplay<'_> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0
                    .wrapping
                    .type_display(self.1[self.0.definition_name_id].as_ref())
                    .fmt(f)
            }
        }

        FieldTypeDisplay(self, subgraphs)
    }

    pub(crate) fn is_list(&self) -> bool {
        self.wrapping.is_list()
    }

    pub(crate) fn inner_is_required(&self) -> bool {
        self.wrapping.inner_is_required()
    }

    pub(crate) fn is_required(&self) -> bool {
        self.wrapping.is_non_null()
    }
}

impl Subgraphs {
    /// Stubbed: intern_field_type needs async_graphql_parser AST type
    pub(crate) fn intern_field_type(&mut self, _field_type_str: &str) -> FieldType {
        let wrapping = Wrapping::default();
        FieldType {
            definition_name_id: self.strings.intern(_field_type_str),
            wrapping,
        }
    }
}
