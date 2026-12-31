# Offline calendar requests in Vietnamese

**Research only, 2026-12-31.** Keep the existing command cards. The new reader can be evaluated as a source of suggestions, but the current error rate rules out automatic edits. The Rust planner is compiled only for tests. No model weights, Python runtime or new permissions enter either app.

## How it works

1. Use the student's calendar to mark words that match courses or tasks. A compact multilingual E5 encoder reads the words and marks once. Its learned heads predict step boundaries, operations, kinds, flags and spans from the original text.
2. Decode up to eight readings with valid BIO transitions. Each step selects objects and describes an operation. A later step can refer to the previous selection. For example, “đánh dấu xong hết trừ lab 42, rồi nhắc mấy cái đó trước hai tiếng” can compose a filter, an exception, a change and a reminder without a template for the sentence.
3. Rust previews each reading against an immutable calendar. It checks the resolved object type, rejects unsupported changes and asks for clarification when a filter or a reference cannot be resolved. It still uses rules for dates, numbers, course aliases and matching. A condition the model **omits** cannot be checked by the planner.
4. Compare the resulting proposals, including their targets. Even a strong consensus can be wrong. No preview writes data. Free time and study plans are parameter proposals, not a solver that finds actual empty slots. The scorer covers calendar effects only. Unsupported commands can be indistinguishable from no action.

The idea of composing operations and referring back to earlier results builds on [Task-Oriented Dialogue as Dataflow Synthesis](https://aclanthology.org/2020.tacl-1.36/). This experiment tests references within one sentence. It does not establish accuracy for multi-turn conversations.

## Results

The development set contains 100 written requests. The test set contains 200 written requests on a different synthetic calendar. Neither is a sample of real student usage or microphone input. Historical experiments already reported aggregate scores on this test set. Use a fresh blind set before any release decision.

| Reader or policy | Dev correct /100 | Test correct /200 | Wrong change proposals / proposed changes on test |
|---|---:|---:|---:|
| Existing reader at 84ed20c | 34 | 75 | 50 / 90 |
| Linear reader | 56 | 97 | 39 / 85 |
| Gemma | 67 | 124 | 29 / 99 |
| E5 with compound sentences | 73 | 127 | 24 / 96 |
| Calendar-aware E5 checkpoint | 79 | 130 | 29 / 99 |
| Compact E5 with FP32 encoder | 79 | 132 | 28 / 99 |
| Compact E5 with INT8 encoder, first reading | 77 | 136 | 27 / 102 |
| INT8, penalize clarification and empty results | 78 | 138 | 33 / 109 |
| INT8, pool equivalent previews | 76 | 136 | 27 / 101 |
| INT8, require agreement | 59 | 116 | 11 / 64 |
| INT8, also restrict to a single simple proposal | 46 | 96 | 7 / 40 |

The old reader covers fewer operations. The other baselines replay saved plans through the same revised planner. The earlier 66% compound E5 result used the previous planner. Checkpoints differ in data as well as architecture. These comparisons do not isolate the effect of calendar features. The INT8 and FP32 exports share a quantized embedding table, tokenizer and output heads. Their ranking reverses between dev and test.

The original scoring convention accepts any clarification when one is required, tolerates partial title overlap and ignores the start of a proposed study window. Strict scoring requires the requested clarification field, exact titles and all session fields. Both compare the set of shown IDs without display order. Each request with at least one change counts as one proposal, including multi-item changes.

- INT8 first reading scored 118/200 strictly, with 40/102 incorrect changes by that standard. It resolved 32/40 single requests, 18/40 bulk requests, 10/15 exceptions, 13/30 chains and 20/25 lookups by the original convention. It asked on 15/20 ambiguous requests, identifying the right field on 10/20. It offered no changes on the 30 no-action requests, but answered two incorrectly.
- The original training log reported 19 unreadable lines in one source. The checkpoint was reused unchanged. The vocabulary export used 5,965 current training utterances. Three test texts matched that snapshot after lowercasing, folding Vietnamese accents and splitting punctuation. No dev texts matched. Excluding those three only for a secondary report gives 133/197 correct, 115/197 strict, with the same 27/102 wrong changes by the original convention. No test examples were used to set thresholds.
- The agreement policy asks when the most supported effect differs from the first or has less than 95% of the retained weight. This is a heuristic, not calibrated confidence. It asks 81 times on 200 test requests. Restricting to single proposals still allows some bulk intents when the model misses their scope.

## Resource measurements

The INT8 files total 24,941,260 bytes including 3,783 tokenizer entries, encoder, embeddings and heads. Exclude the FP32 comparison file. Runtime libraries are additional. On an i7-13620H with two inference threads, five warmups and 200 requests, median latency was 9.2 ms and p95 was 20.0 ms. These timings include tokenization, calendar marking, inference, eight candidate previews and local process communication. They exclude startup, speech recognition and UI. Peak RSS for the Python reader was about 119 MiB. The optimized Rust test process reported about 54 MiB high-water usage, which can include inherited memory at process creation. These are process figures, not incremental memory in Lumus.

The timing run used a small Rust test harness with the shared command module at opt-level 2. The full unoptimized desktop and Android core test binaries reproduced all dev counts on the same host. Their p95 was 66 and 67 ms respectively. No phone latency, energy or RAM measurements were made.

## Reproduce locally

The experiment requires a compatible local checkpoint, the training text snapshot and the private evaluation folders. These are separate from Git. Use Python 3.12 with NumPy 2.6.0, tokenizers 0.23.3 and onnxruntime 1.32.0. Export also used torch 2.11.0, transformers 5.27.1, onnx 1.24.0 and the cached intfloat/multilingual-e5-small tokenizer and configuration at revision 614241f622f53c4eeff9890bdc4f31cfecc418b3. The checkpoint came from the original tag2.py run with seed 0, MORE=5000 and 12 epochs. The labels file fixes the order of the trained heads.

Run from this directory. Set CHECKPOINT to the model.pt file, TRAIN to a plain text file with one training sentence per line, PACK to a new directory, and DEV to the folder with calendar.jsonl and test.jsonl. The latter contains text, group, ask and ok, an array of acceptable effect arrays. Use the test executable printed by Cargo for BINARY. On Android core use the library test executable instead.

```sh
export HF_HUB_OFFLINE=1 OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=2 TOKENIZERS_PARALLELISM=false
python export.py "$CHECKPOINT" "$TRAIN" "$PACK"
python -m unittest test_bench
cargo test --manifest-path ../../../apps/desktop/Cargo.toml --bin lumus --no-run
python bench.py "$BINARY" "$PACK" "$DEV" dev-int8.json
python bench.py "$BINARY" "$PACK" "$DEV" dev-fp32.json --precision fp32
```

Use a new output filename for each run. Freeze the policy before substituting the held-out folder for DEV. The default clock is 2027-03-10 14:20 local time. The benchmark writes only aggregate metrics.

## Follow-up on unseen calendars

The primary measure for this round is **strict correctness for the entire request**. The >90% goal remains open. The final candidate has 24,952,986 bytes of runtime assets plus runtime dependencies. All calendars and utterances are synthetic. The old baseline in this table is the earlier INT8 first reading with its original planner.

| Calendar | Old baseline | First revision | Final revision | Incorrect proposals / all proposals, final |
|---|---:|---:|---:|---:|
| A, repeat evaluation | 48/100 | 54/100 | 62/100 | 13/50 |
| B, repeat evaluation | 54/100 | 60/100 | 70/100 | 14/57 |
| C, fresh blind evaluation | 50/100 | 62/100 | 70/100 | 11/55 |

Separate writers prepared training examples, a second development calendar and the blind sets. The first revision was frozen before scoring A and B. Their aggregate results were already known during the second round. The final weights, inference policy, evaluator and Rust binary were hashed before scoring C. A and B were then replayed with the same frozen candidate. The 300 texts had no exact matches against the saved training text snapshots or the two development sets after case, accent and punctuation normalization. This check excludes transient random training variants and does not detect semantic overlap.

- On C, the final candidate got 18/20 individual requests, 14/20 group changes, 4/8 exceptions, 6/15 chains, 11/12 lookups, 4/10 clarifications and 13/15 no-action requests right. It proposed a change on one no-action request. The old baseline had 24 wrong proposals out of 56. Requiring agreement still gave 4 wrong out of 25 and reduced strict correctness to 48/100.
- The same weights with the earlier planner and original casing scored 62/100 on C. Revising the planner alone gave 63/100. Lowercasing the encoder input gave 70/100. Original strings supply titles and room names. On the historical 200-request set only the first revision was tested this round, reaching 132/200 strict.
- The final candidate scored 88/100 on dev7 and 82/100 on dev-c. The first revision had reached 91/100 on dev7. Hand-annotated plans passed directly to Rust scored 96 and 95 respectively. Out of 200 development requests the correct effects were present in the eight retained alternatives 187 times. This diagnostic uses development answers and cannot be used to pick a prediction. Seventeen failures involved ranking and thirteen lacked a correct option. Measure both when evaluating a learned ranker.
- The optimized harness and the full desktop and Android core test binaries agreed on every aggregate policy metric for dev-c on the same host. No live changes were performed.

### Training and replay

The local research workspace is `/mnt/data/lenh-thu/agent/v8`. It holds the isolated trainer, datasets, per-run configurations, checkpoints and metrics. The selection manifests and aggregate scores are in `eval8`, `eval9` and `repeat9`. The training data and binaries remain outside Git. The initial checkpoint and dependencies are as above. The extra examples use [compositional augmentation](https://aclanthology.org/2022.naacl-main.12/). Seven continuations each used seed 17, batch size 32, four epochs and a 240-second cap. The learning rates were 0.00002 for the encoder and 0.0001 for the other trainable tensors. Input embeddings were frozen.

Starting with 5,965 training rows, the mixed run added 1,560 composed examples. The relations run added another 619, and human added 370 independently written examples. The selected pack uses [uniform weight averaging](https://proceedings.mlr.press/v162/wortsman22a.html) of aligned checkpoints from these three runs, selected on development scores. Later experiments adding 1,600 training-only variants and 380 contrastive examples did not beat the selected pack on the two development calendars combined. The new data generator preserves step boundaries, substitutes names and adds withdrawn requests. It runs only during dataset preparation.

To rebuild the selected pack, use the experiment directory as the working directory, set RUN to the local research workspace and OUT to a fresh empty directory. Only average checkpoints trained from a common initialization with identical token and label ordering. The script checks tensor compatibility and frozen weights. The evaluation uses the `simple` policy, which subtracts one log-score unit per extra step or recurring scope and prevents a write from replacing a leading non-write.

```sh
python -m unittest test_bench test_diversify
python average.py "$OUT/mean" "$RUN/mixed/epoch-3.pt" "$RUN/relations/epoch-3.pt" "$RUN/human/epoch-1.pt"
python export.py "$OUT/mean/epoch-1.pt" "$OUT/mean/train.txt" "$OUT/pack"
python bench.py "$BINARY" "$OUT/pack" "$RUN/dev-c" "$OUT/dev.json" --lowercase
python diversify.py "$RUN/human/training.jsonl" "$OUT/variants.txt" --seed 17
```

## Next decision

Start with read-only lookups and editable previews for single changes in an internal trial. Show the resolved object, old and new values and a confirmation button. Ask for the missing field when interpretations conflict. Keep deletes, recurring changes and multi-step edits out of the trial. Check the original object again before saving. Collect opt-in correction categories and evaluate on new calendars, similar titles, negation, missing fields and real speech transcripts before expanding scope. Track wrong proposals alongside coverage, clarify rate and exact effect accuracy.
