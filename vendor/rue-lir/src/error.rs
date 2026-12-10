use clvk_traits::ToClvkError;
use clvkr::error::EvalErr;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("CLVK error: {0}")]
    Clvk(#[from] EvalErr),

    #[error("Conversion error: {0}")]
    Conversion(#[from] ToClvkError),
}

pub type Result<T> = std::result::Result<T, Error>;
