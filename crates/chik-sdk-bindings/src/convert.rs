use std::sync::{Arc, Mutex};

use chik_sdk_driver::{HashedPtr, SpendContext};
use clvk_traits::ToClvk;
use clvkr::{Allocator, NodePtr};

use crate::{Program, Spend};

pub(crate) trait AsProgram {
    type AsProgram;

    fn as_program(&self, clvk: &Arc<Mutex<SpendContext>>) -> Self::AsProgram;
}

pub(crate) trait AsPtr {
    type AsPtr;

    fn as_ptr(&self, allocator: &Allocator) -> Self::AsPtr;
}

impl AsProgram for NodePtr {
    type AsProgram = Program;

    fn as_program(&self, clvk: &Arc<Mutex<SpendContext>>) -> Self::AsProgram {
        Program(clvk.clone(), *self)
    }
}

impl AsProgram for HashedPtr {
    type AsProgram = Program;

    fn as_program(&self, clvk: &Arc<Mutex<SpendContext>>) -> Self::AsProgram {
        Program(clvk.clone(), self.ptr())
    }
}

impl AsPtr for Program {
    type AsPtr = HashedPtr;

    fn as_ptr(&self, allocator: &Allocator) -> Self::AsPtr {
        HashedPtr::from_ptr(allocator, self.1)
    }
}

impl AsProgram for chik_sdk_driver::Spend {
    type AsProgram = Spend;

    fn as_program(&self, clvk: &Arc<Mutex<SpendContext>>) -> Self::AsProgram {
        Spend {
            puzzle: Program(clvk.clone(), self.puzzle),
            solution: Program(clvk.clone(), self.solution),
        }
    }
}

/// Allocates each condition, and wraps it in a [`Program`] that shares the context.
pub(crate) fn conditions_to_programs<T>(
    ctx: &mut SpendContext,
    clvk: &Arc<Mutex<SpendContext>>,
    conditions: impl IntoIterator<Item = T>,
) -> binky::Result<Vec<Program>>
where
    T: ToClvk<Allocator>,
{
    conditions
        .into_iter()
        .map(|condition| Ok(Program(clvk.clone(), ctx.alloc(&condition)?)))
        .collect()
}
