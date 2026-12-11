use chik_rue_hir::{ConstExpr, Hir};
use chik_rue_types::TypeId;
use log::debug;
use rue_ast::{AstConstExpr, AstNode};
use rue_diagnostic::SrcLoc;

use crate::{BlockKind, Compiler, compile_block};

pub fn compile_const_expr(
    ctx: &mut Compiler,
    expr: &AstConstExpr,
    expected_type: Option<TypeId>,
) -> chik_rue_hir::Value {
    let value = if let Some(block) = expr.block() {
        compile_block(ctx, &block, BlockKind::Expr, expected_type, true)
    } else {
        debug!("Unresolved const expression block");
        ctx.builtins().unresolved.clone()
    };

    let loc = SrcLoc::new(ctx.source().clone(), expr.syntax().text_range().into());
    let hir = ctx.alloc_hir(Hir::Const(ConstExpr {
        value: value.hir,
        loc,
        result: None,
    }));

    value.with_hir(hir)
}
