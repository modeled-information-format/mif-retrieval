//! Each model gives what its published Python code gives. `just test-models`
//! runs these: they download the models and need an optimized build.

#[cfg(test)]
mod reference {
    use mif_retrieval_models::Models;
    use serde_json::Value;

    fn reference() -> Value {
        serde_json::from_str(include_str!("reference/reference.json")).unwrap()
    }

    fn texts(reference: &Value) -> Vec<&str> {
        let texts = reference["texts"].as_array().unwrap();
        texts.iter().map(|t| t.as_str().unwrap()).collect()
    }

    fn cosine(a: &[f32], b: &[f32]) -> f32 {
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
    }

    #[test]
    #[ignore = "loads a model"]
    fn vectors_are_those_of_the_reference() {
        let reference = reference();
        let texts = texts(&reference);
        let models = Models::built_in().unwrap();
        let models = models.with_embedder("gte-modernbert-base").unwrap();
        let model = models.load_embedder().unwrap();
        assert_eq!(reference["vectors"]["model"], model.id().to_string());
        let expected: Vec<Vec<f32>> =
            serde_json::from_value(reference["vectors"]["values"].clone()).unwrap();
        let vectors = model.embed_passages(&texts).unwrap();
        assert_eq!((vectors.len(), expected.len()), (20, 20));
        for ((text, vector), expected) in texts.iter().zip(&vectors).zip(&expected) {
            assert_eq!(vector.len(), model.dims());
            assert!((cosine(vector, vector) - 1.0).abs() < 1e-5);
            let similarity = cosine(vector, expected);
            println!("{similarity:.6} {text:.40}");
            assert!(similarity >= 0.999, "{similarity} for {text}");
            // Neither its neighbours in a batch nor a second call change it.
            let alone = model.embed_query(text).unwrap();
            assert!(cosine(vector, &alone) >= 0.9999, "{text}");
        }
    }

    #[test]
    #[ignore = "loads a model"]
    fn scores_are_those_of_the_reference() {
        let reference = reference();
        let texts = texts(&reference);
        let question = reference["question"].as_str().unwrap();
        let model = Models::built_in().unwrap().load_reranker().unwrap();
        assert_eq!(reference["scores"]["model"], model.id().to_string());
        let expected: Vec<f32> =
            serde_json::from_value(reference["scores"]["values"].clone()).unwrap();
        let scores = model.score(question, &texts).unwrap();
        assert_eq!((scores.len(), expected.len()), (20, 20));
        for ((text, score), expected) in texts.iter().zip(&scores).zip(&expected) {
            println!("{score:9.5} {expected:9.5} {text:.40}");
            assert!(
                (score - expected).abs() <= 1e-3,
                "{score} {expected} for {text}"
            );
        }
        assert!(model.score(question, &[]).unwrap().is_empty());
    }
}
