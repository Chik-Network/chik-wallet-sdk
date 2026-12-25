use clvk_traits::{ClvkDecoder, ClvkEncoder, FromClvk, FromClvkError, ToClvk, ToClvkError};

/// A constant in a condition, such as its opcode, which only matches its canonical encoding.
///
/// Integers can be decoded from atoms with redundant leading bytes, so `0x0033` would otherwise
/// match the `CREATE_COIN` opcode `51`. But consensus and puzzles compare these values by their
/// exact bytes (like CLVK's `=` operator), so to them `(0x0033 ...)` is an unknown condition. The
/// `conditions!` macro wraps every constant field in this type so that parsing agrees with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Canonical<T>(pub T);

impl<D: ClvkDecoder, T: FromClvk<D>> FromClvk<D> for Canonical<T> {
    fn from_clvk(decoder: &D, node: D::Node) -> Result<Self, FromClvkError> {
        if let Ok(atom) = decoder.decode_atom(&node)
            && !is_canonical(atom.as_ref())
        {
            return Err(FromClvkError::Custom(
                "constant has a non-canonical encoding".to_string(),
            ));
        }

        T::from_clvk(decoder, node).map(Self)
    }
}

impl<E: ClvkEncoder, T: ToClvk<E>> ToClvk<E> for Canonical<T> {
    fn to_clvk(&self, encoder: &mut E) -> Result<E::Node, ToClvkError> {
        self.0.to_clvk(encoder)
    }
}

/// Whether an integer atom has no redundant leading byte. Zero is only canonical as nil.
fn is_canonical(atom: &[u8]) -> bool {
    match atom {
        [0x00] => false,
        [0x00, next, ..] => next & 0x80 != 0,
        [0xff, next, ..] => next & 0x80 == 0,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use chiklisp::classic::clvk_tools::binutils::assemble;
    use clvkr::{Allocator, NodePtr};
    use rstest::rstest;

    use crate::Condition;

    use super::*;

    #[rstest]
    #[case(&[], true)]
    #[case(&[0x00], false)]
    #[case(&[0x33], true)]
    #[case(&[0x00, 0x33], false)]
    #[case(&[0x00, 0x80], true)]
    #[case(&[0x8f], true)]
    #[case(&[0xff, 0x8f], false)]
    #[case(&[0xff, 0x7f], true)]
    fn test_canonical_constant(#[case] atom: &[u8], #[case] canonical: bool) {
        let mut allocator = Allocator::new();
        let ptr = allocator.new_atom(atom).unwrap();

        assert_eq!(
            Canonical::<i32>::from_clvk(&allocator, ptr).is_ok(),
            canonical
        );
    }

    /// Conditions are only recognized by their exact opcode and magic amount, like consensus and the puzzles do.
    #[rstest]
    #[case(
        "(51 0x0101010101010101010101010101010101010101010101010101010101010101 1)",
        Condition::is_create_coin
    )]
    #[case(
        "(0x0033 0x0101010101010101010101010101010101010101010101010101010101010101 1)",
        is_other
    )]
    #[case("(51 () -113)", Condition::is_melt_singleton)]
    #[case("(51 () 0xff8f)", is_other)]
    #[case(
        "(51 0x0101010101010101010101010101010101010101010101010101010101010101 -113)",
        Condition::is_melt_singleton
    )]
    #[case("(51 () -113 () ())", Condition::is_run_cat_tail)]
    #[case("(0x0033 () -113 () ())", is_other)]
    fn test_canonical_condition(#[case] source: &str, #[case] expected: fn(&Condition) -> bool) {
        let mut allocator = Allocator::new();
        let ptr = assemble(&mut allocator, source).unwrap();

        let condition = Condition::<NodePtr>::from_clvk(&allocator, ptr).unwrap();

        assert!(expected(&condition), "{condition:?}");
    }

    fn is_other(condition: &Condition) -> bool {
        matches!(condition, Condition::Other(_))
    }
}
