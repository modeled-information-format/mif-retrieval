//! The small models: the default embedder and the fallback reranker.

use candle_nn::{Linear, Module, linear};
use candle_transformers::models::bert::{BertModel, Config};

use crate::checkpoint::{Checkpoint, Input, Tokens};
use crate::workers::each;
use crate::{Embedder, ModelError, ModelId, Reranker};

/// The embedder of `mif-embed`, which the phase 0 baselines were made with.
pub struct MiniLm {
    id: ModelId,
    embedder: mif_embed::Embedder,
}

impl MiniLm {
    /// Loads the model `id`, downloading it the first time.
    ///
    /// `mif-embed` loads whatever commit the cache calls `main`, and would
    /// download it with a Hugging Face login saved on the machine. So the
    /// files are put in the cache first, without one, and another commit than
    /// `id`'s is refused.
    pub fn load(id: &ModelId) -> Result<Self, ModelError> {
        let files = Checkpoint::open(id)?;
        files.cache_as_main(&["config.json", "tokenizer.json", "model.safetensors"])?;
        let embedder = mif_embed::Embedder::load()?;
        let (repository, revision) = (embedder.model_id(), embedder.model_revision());
        if repository != id.repository || revision != Some(id.revision.as_str()) {
            let found = format!("mif-embed loaded {repository}@{}", revision.unwrap_or("?"));
            return Err(files.unusable("refs/main", &found));
        }
        Ok(Self {
            id: id.clone(),
            embedder,
        })
    }
}

impl Embedder for MiniLm {
    fn id(&self) -> &ModelId {
        &self.id
    }

    fn dims(&self) -> usize {
        384
    }

    fn count_tokens(&self, text: &str) -> usize {
        self.embedder.token_count(text).unwrap_or(text.len())
    }

    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        each(texts, |text| self.embed_query(text))
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        Ok(self.embedder.embed(text)?)
    }
}

/// A small BERT that reads the question and the passage together.
pub struct MiniLmCrossEncoder {
    id: ModelId,
    model: BertModel,
    pooler: Linear,
    classifier: Linear,
    tokens: Tokens,
}

impl MiniLmCrossEncoder {
    /// Loads the model `id`, downloading it the first time.
    pub fn load(id: &ModelId) -> Result<Self, ModelError> {
        let files = Checkpoint::open(id)?;
        let config: Config = files.json("config.json")?;
        let size = config.hidden_size;
        let (model, pooler, classifier) = files.weights(
            |name| name,
            &["bert.embeddings.position_ids"],
            |vb| {
                Ok((
                    BertModel::load(vb.pp("bert"), &config)?,
                    linear(size, size, vb.pp("bert.pooler.dense"))?,
                    linear(size, 1, vb.pp("classifier"))?,
                ))
            },
        )?;
        Ok(Self {
            id: id.clone(),
            model,
            pooler,
            classifier,
            tokens: files.tokenizer()?,
        })
    }

    fn run(&self, input: &Input) -> candle_core::Result<f32> {
        let output = self
            .model
            .forward(&input.ids, &input.types, Some(&input.mask))?;
        let first = output.narrow(1, 0, 1)?.squeeze(1)?.contiguous()?;
        let pooled = self.pooler.forward(&first)?.tanh()?;
        self.classifier
            .forward(&pooled)?
            .flatten_all()?
            .get(0)?
            .to_scalar()
    }
}

impl Reranker for MiniLmCrossEncoder {
    fn id(&self) -> &ModelId {
        &self.id
    }

    fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
        each(passages, |passage| {
            // The model gives a logit, which may be negative.
            let logit = self.run(&self.tokens.read((query, *passage))?)?;
            Ok(1.0 / (1.0 + (-logit).exp()))
        })
    }
}
