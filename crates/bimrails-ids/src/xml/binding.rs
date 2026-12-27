//! Where the values of the model are located in the XML.

use super::tree::Element;
use crate::rules::{Holds, Member};

/// Where the values of a field, or of a variant of a choice, are located.
pub(crate) struct Binding {
    pub(crate) member: &'static Member,
    /// Names of the elements that lead to the value. The last one can also be:
    ///
    /// - `@` and the name of an attribute, or several of them separated by spaces
    /// - `*` for its children, named by the variants
    pub(crate) path: &'static [&'static str],
    /// The values are written in the order of their variants.
    pub(crate) is_sorted: bool,
    /// [`Bindings::BINDINGS`] of the type of the value. A function, because the tables are
    /// constants, which cannot refer to each other directly.
    pub(crate) variants: fn() -> &'static [Self],
}

/// The locations of the parts of a type, for reading and writing.
pub(crate) trait Bindings {
    /// The fields of a struct or the variants of a choice.
    const BINDINGS: &'static [Binding] = &[];
}

impl Bindings for String {}

impl<T: Bindings> Bindings for Box<T> {
    const BINDINGS: &'static [Binding] = T::BINDINGS;
}

impl Binding {
    /// The names of the elements above the values, and the last name of the path.
    pub(crate) fn split_path(&self) -> (&'static [&'static str], &'static str) {
        let (last, above) = self.path.split_last().unwrap_or((&"", &[]));
        (above, last)
    }

    /// Whether each value is an attribute of an element of its own.
    pub(crate) fn is_repeated(&self) -> bool {
        let (_, last) = self.split_path();
        self.member.holds == Holds::Many && self.member.words == 0 && last.starts_with('@')
    }
}

/// The index of the variant that the element stands for.
pub(crate) fn variant(variants: &[Binding], element: &Element) -> Option<usize> {
    let mut variants = variants.iter();
    variants.position(|variant| variant.split_path().1 == element.name)
}
