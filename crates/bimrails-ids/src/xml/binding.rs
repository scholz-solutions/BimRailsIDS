use super::tree::Element;
use crate::rules::{Holds, Member};

/// Where the values of a field, or of a variant of a choice, are located.
pub(crate) struct Binding {
    pub(crate) member: &'static Member,
    /// Names of the elements that lead to the values.
    pub(crate) above: &'static [&'static str],
    /// The name of the elements with the values, or:
    ///
    /// - `@` and the name of an attribute, or several of them separated by spaces
    /// - `*` for all children, named by the variants
    pub(crate) last: &'static str,
    /// How many words the text of a value has, because the attributes separate them by
    /// spaces; 0 for any text.
    pub(crate) words: usize,
    /// The values are written in the order of their variants.
    pub(crate) is_sorted: bool,
    /// [`Bindings::BINDINGS`] of the type of the value.
    pub(crate) inner: &'static [Self],
    /// [`Bindings::TEXTS`] of the type of the value.
    pub(crate) texts: &'static [(&'static str, &'static str)],
}

/// The locations of the parts of a type, for reading and writing.
pub(crate) trait Bindings {
    /// The fields of a struct or the variants of a choice.
    const BINDINGS: &'static [Binding] = &[];
    /// The texts of a value list that are other ones in the file.
    const TEXTS: &'static [(&'static str, &'static str)] = &[];
}

impl Bindings for String {}

impl<T: Bindings> Bindings for Box<T> {
    const BINDINGS: &'static [Binding] = T::BINDINGS;
}

impl Binding {
    /// Whether each value is an attribute of an element of its own.
    pub(crate) fn is_repeated(&self) -> bool {
        self.member.holds == Holds::Many && self.words == 0 && self.last.starts_with('@')
    }
}

/// The index of the variant that the element stands for.
pub(crate) fn variant(variants: &[Binding], element: &Element) -> Option<usize> {
    let mut variants = variants.iter();
    variants.position(|variant| variant.last == element.name)
}
