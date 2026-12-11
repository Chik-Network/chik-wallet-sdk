use std::cell::RefCell;

use chik_rue_clvk::disassemble_value;
use clvk_traits::{FromClvk, destructure_tuple, match_tuple};
use clvkr::{
    Allocator, ChikDialect, ClvkFlags, MEMPOOL_MODE, NodePtr,
    dialect::{Dialect, OperatorSet},
    error::EvalErr,
    reduction::Reduction,
};
use colored::Colorize;

use crate::ClvkOp;

/// The flags used to run Rue programs. These match mempool mode, with keccak256 enabled, and
/// with modpow left enabled (`DISABLE_OP` turns it off in newer versions of mempool mode).
pub const CLVK_FLAGS: ClvkFlags = MEMPOOL_MODE
    .union(ClvkFlags::ENABLE_KECCAK_OPS_OUTSIDE_GUARD)
    .difference(ClvkFlags::DISABLE_OP);

/// The cost charged for each byte of a serialized program. This is `cost_per_byte` in the
/// network's consensus constants, which aren't available from `clvkr` itself.
pub const COST_PER_BYTE: u64 = 12_000;

#[derive(Debug, Clone)]
pub struct PrintMessage {
    pub srcloc: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct DebugDialect {
    flags: ClvkFlags,
    stdout: bool,
    log: RefCell<Vec<PrintMessage>>,
}

impl DebugDialect {
    pub fn new(flags: ClvkFlags, stdout: bool) -> Self {
        Self {
            flags,
            stdout,
            log: RefCell::new(Vec::new()),
        }
    }

    pub fn log(&self) -> Vec<PrintMessage> {
        self.log.borrow().clone()
    }

    fn inner(&self) -> ChikDialect {
        ChikDialect::new(self.flags)
    }
}

impl Dialect for DebugDialect {
    fn quote_kw(&self) -> u32 {
        self.inner().quote_kw()
    }

    fn apply_kw(&self) -> u32 {
        self.inner().apply_kw()
    }

    fn softfork_kw(&self) -> u32 {
        self.inner().softfork_kw()
    }

    fn softfork_extension(&self, ext: u32) -> OperatorSet {
        self.inner().softfork_extension(ext)
    }

    fn flags(&self) -> ClvkFlags {
        self.flags
    }

    fn gc_candidate(&self, allocator: &Allocator, op: NodePtr) -> bool {
        self.inner().gc_candidate(allocator, op)
    }

    fn op(
        &self,
        allocator: &mut Allocator,
        op: NodePtr,
        args: NodePtr,
        max_cost: u64,
        extensions: OperatorSet,
    ) -> Result<Reduction, EvalErr> {
        if allocator.atom(op).as_ref() == ClvkOp::DebugPrint.to_atom() {
            let Some(destructure_tuple!(srcloc, value, _)) =
                <match_tuple!(String, NodePtr, NodePtr)>::from_clvk(allocator, args).ok()
            else {
                return Err(EvalErr::InvalidNilTerminator(args));
            };

            let message = disassemble_value(allocator, value);

            if self.stdout {
                eprintln!("{}: {}", srcloc.cyan().bold(), message);
            }

            self.log.borrow_mut().push(PrintMessage { srcloc, message });

            return Ok(Reduction(0, NodePtr::NIL));
        }

        self.inner().op(allocator, op, args, max_cost, extensions)
    }

    fn allow_unknown_ops(&self) -> bool {
        self.inner().allow_unknown_ops()
    }
}
