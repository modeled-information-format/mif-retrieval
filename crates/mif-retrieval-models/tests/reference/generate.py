"""Writes reference.json: what each model's published Python code (the
`transformers` example on its model card) gives for the texts below. The Rust
models must give the same (tests/reference.rs).

    uv run --no-project --with torch==2.15.0 --with transformers==5.27.1 \
        python -I crates/mif-retrieval-models/tests/reference/generate.py

Everything in the texts is invented.
"""
import json
import pathlib
import tomllib

import torch
import torch.nn.functional as F
from transformers import AutoModel, AutoModelForSequenceClassification, AutoTokenizer

HERE = pathlib.Path(__file__).parent
MODELS = tomllib.loads((HERE / "../../models.toml").read_text())
MAX_TOKENS = 512

QUESTION = "How do growers keep copper rings from tarnishing?"
TEXTS = [
    "Copper rings keep slugs away from seedlings.",
    "Tarnish",
    "How do growers keep copper rings from tarnishing?",
    "Copper Rings | note | growers/notes\nUse\nRub each ring with vinegar every two weeks and dry it well.",
    "The board met on 3 March 2031 and moved the spring fair to the lower field.",
    "Die Kupferringe werden alle zwei Wochen mit Essig gereinigt.",
    "銅の輪は二週間ごとに酢で磨きます。",
    "Les anneaux de cuivre éloignent les limaces, même après la pluie.",
    "| Bed | Crop | Rings |\n| --- | --- | --- |\n| A1 | Kale | 12 |\n| B4 | Chard | 7 |",
    "```rust\nfn rings(beds: usize) -> usize {\n    beds * 12\n}\n```",
    "Rings stay bright for 14 days, 21 under cover, and 9.5 in salt air (n = 48).",
    "No ring is needed where the bed stands on gravel.",
    "Frost came early. The beans were lost, the kale was not.",
    "See [the fair plan](../board/fair.md) and `rings.toml` for the sizes.",
    "🐌 Slugs: 41 found, 0 inside a ring 🎉",
    "  leading and   inner    spaces \t and a tab  ",
    "A watering budget sets how much each bed may use in a week. When a bed reaches it, the valve closes until Monday. " * 3,
    "The ring is cut from sheet copper, bent around a post, and pressed into the soil so that four centimetres stand above it. " * 12,
    "Growers disagree about vinegar: some say it wears the metal, others that the shine is what keeps slugs off. " * 40,
    "?",
]


def load(kind, name, auto):
    entry = MODELS[kind][name]
    where = {"revision": entry["revision"]}
    tokenizer = AutoTokenizer.from_pretrained(entry["repository"], **where)
    model = auto.from_pretrained(entry["repository"], dtype=torch.float32, **where).eval()
    return f'{entry["repository"]}@{entry["revision"]}', tokenizer, model


def main():
    torch.set_grad_enabled(False)
    options = {"padding": True, "truncation": True, "max_length": MAX_TOKENS, "return_tensors": "pt"}

    gte, tokenizer, model = load("embedders", "gte-modernbert-base", AutoModel)
    vectors = []
    for text in TEXTS:
        output = model(**tokenizer([text], **options))
        vectors.append(F.normalize(output.last_hidden_state[:, 0], p=2, dim=1)[0].tolist())

    name, tokenizer, model = load("rerankers", "ms-marco-MiniLM-L-6-v2", AutoModelForSequenceClassification)
    scores = [
        model(**tokenizer([QUESTION], [text], **options)).logits[0, 0].item() for text in TEXTS
    ]
    result = {
        "question": QUESTION,
        "texts": TEXTS,
        "vectors": {"model": gte, "values": [[round(x, 6) for x in v] for v in vectors]},
        "scores": {"model": name, "values": [round(x, 5) for x in scores]},
    }
    text = json.dumps(result, ensure_ascii=False, separators=(",", ":"))
    (HERE / "reference.json").write_text(text + "\n")


if __name__ == "__main__":
    main()
