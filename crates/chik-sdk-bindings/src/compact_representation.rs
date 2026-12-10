pub trait CompactLineageProofExt
where
    Self: Sized,
{
    fn from_lineage_proof(proof: chik_puzzle_types::LineageProof) -> binky::Result<Self>;
}

impl CompactLineageProofExt for chik_sdk_types::puzzles::CompactLineageProof {
    fn from_lineage_proof(proof: chik_puzzle_types::LineageProof) -> binky::Result<Self> {
        Ok(proof.into())
    }
}

pub trait CompactCoinProofExt {}

impl CompactCoinProofExt for chik_sdk_types::puzzles::CompactCoinProof {}
