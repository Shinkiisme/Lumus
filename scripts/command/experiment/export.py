"""Export the existing E5 checkpoint. Vocabulary is built only from training utterances."""

import json
import re
import sys
import unicodedata
from pathlib import Path

import numpy as np
import torch
from onnxruntime.quantization import QuantType, quantize_dynamic
from tokenizers import Tokenizer
from transformers import AutoConfig, AutoTokenizer, BertModel


def flat(text):
    s = unicodedata.normalize("NFD", text.lower().replace("đ", "d"))
    return "".join(c for c in s if unicodedata.category(c) != "Mn")


name = "intfloat/multilingual-e5-small"
checkpoint, train, dest = map(Path, sys.argv[1:])
dest.mkdir()
tok = AutoTokenizer.from_pretrained(name).backend_tokenizer
used = set()
for t in train.read_text().splitlines():
    for text in (t, flat(t), t.lower(), t.upper()):
        used.update(
            tok.encode(re.findall(r"\w+|[^\w\s]", text), is_pretokenized=True).ids
        )
data = json.loads(tok.to_str())
vocab = data["model"]["vocab"]
used.update(x["id"] for x in data["added_tokens"])
used.update(
    i
    for i, (s, _) in enumerate(vocab)
    if len(s.strip("▁")) <= 1
    and all(
        ord(c) < 256
        or c in "▁đĐ"
        or 0x100 <= ord(c) < 0x250
        or 0x1E00 <= ord(c) < 0x1F00
        for c in s
    )
)
keep = sorted(used)
data["model"]["vocab"] = [vocab[i] for i in keep]
for x in data["added_tokens"]:
    x["id"] = keep.index(x["id"])
Tokenizer.from_str(json.dumps(data)).save(str(dest / "tokenizer.json"), pretty=False)
print("Pieces:", len(keep))
s = torch.load(checkpoint, weights_only=True, map_location="cpu", mmap=True)
params = {k[4:]: v for k, v in s.items() if k.startswith("enc.")}
emb = params.pop("embeddings.word_embeddings.weight")[keep]
scale = emb.abs().amax(1, keepdim=True).clamp_min(1e-9) / 127
np.savez(
    dest / "weights.npz",
    tokens=(emb / scale).round().to(torch.int8).numpy(),
    scale=scale.numpy(),
    **{k: v.numpy() for k, v in s.items() if not k.startswith("enc.")},
)
labels = Path(__file__).with_name("labels.json").read_text()
for k, v in json.loads(labels).items():
    assert len(v) == len(
        s[{"ops": "op", "kinds": "kind", "flags": "flag", "tags": "tag"}[k] + ".bias"]
    )
(dest / "labels.json").write_text(labels)


class Encoder(torch.nn.Module):
    def __init__(self):
        super().__init__()
        cfg = AutoConfig.from_pretrained(name)
        cfg.vocab_size = len(keep)
        cfg._attn_implementation = "eager"
        self.enc = BertModel(cfg)
        params["embeddings.word_embeddings.weight"] = emb
        self.enc.load_state_dict(params)

    def forward(self, x):
        return self.enc(inputs_embeds=x).last_hidden_state


net = Encoder().eval()
torch.onnx.export(
    net,
    emb[:12].unsqueeze(0),
    str(dest / "fp32.onnx"),
    dynamo=False,
    input_names=["x"],
    output_names=["y"],
    dynamic_axes={"x": {1: "length"}, "y": {1: "length"}},
    opset_version=17,
)
quantize_dynamic(
    dest / "fp32.onnx",
    dest / "int8.onnx",
    weight_type=QuantType.QInt8,
    per_channel=True,
    op_types_to_quantize=["MatMul"],
)
