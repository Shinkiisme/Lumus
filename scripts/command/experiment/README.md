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

## Learned ranking of calendar previews

The frozen ranker **did not reach 90%**. The recommended decision is to leave both apps unchanged. On the two new calendars it gave 112 correct requests out of 200 and 41 incorrect change proposals. The previous compact reader gave 110 correct and 38 incorrect proposals. With all available previews, even a perfect selection would have reached only 154/200. To exceed 90%, at least 27 of the 46 missing answers would have to be generated, even with perfect ranking.

### Study design

Three independent training calendars contain 500 written requests with expected effects (200, 150 and 150). Earlier experiments used training-only program annotations with generated calendars, pairwise regression, word context statistics and boosted trees. Those were development comparisons. The final listwise ranker used the 500 directly annotated requests. The inputs to the ranker are relative E5 scores, agreement on calendar effects, alignment of names and numbers, plan structure and properties of the preview. There are no sentence lookup tables, raw course names or calendar IDs in the ranker weights.

For each training request, the loss maximizes the sum of probabilities of all correct plans, with extra weight on incorrect edits in the denominator. Only groups with both correct and incorrect alternatives can distinguish plans, yielding 343 informative training groups for the selected model. All requests count at evaluation. The fit is deterministic on CPU. No encoder weights were updated.

We selected the two-pack ranker with 16 readings per encoder, risk factor 9 and L2 penalty 10 on the two development calendars. It tied the 8-reading version on strict accuracy and proposed one fewer wrong change. Each pack is an INT8 export of the same multilingual E5 architecture. The primary pack is the previous three-checkpoint average. The second is epoch 3 of the contrastive training run. Together they occupy 50,105,259 bytes plus the small JSON ranker and inference runtime.

The held-out authors wrote separate new schedules D and E with 100 cases each. We froze the model selection, hashes, policies and input files before scoring. The development and held-out answers never enter feature extraction, training or prediction. An audit found no exact text duplicates after case, accent and punctuation normalization between D/E and the saved training snapshots, development sets and prior evaluations. This cannot rule out shared phrasing or overlap with transient augmentation. All results concern synthetic written requests. The earlier A/B/C sets are secondary repeat evaluations.

### Results

| Method | Dev correct /200 | D + E correct /200 | Wrong changes / proposals on D + E |
|---|---:|---:|---:|
| Previous single pack and simple policy | 170 | 110 | 38 / 104 |
| Single pack, learned ranker, width 8 | 171 | 112 | 40 / 109 |
| Two packs, learned ranker, width 8 | 177 | 112 | 40 / 109 |
| Two packs, equal vote by normalized effect mass, width 16 | 169 | 113 | 34 / 104 |
| **Preselected two-pack ranker, width 16** | **177** | **112** | **41 / 110** |

The primary result comprised 58/100 on D and 54/100 on E. It corrected 8 requests and regressed on 6, with no clear evidence of a general improvement. Four of 30 no-action requests still produced changes. The single pack at width 8 contained at least one correct answer on 142/200 requests. Increasing width to 16 raised that to 151. Adding the second pack raised it to 154. Median times for the single and dual (width 16) rankers were about 11–12 ms and 28–30 ms respectively on this host with the optimized Rust test harness. This excludes startup and UI. On the older three calendars strict accuracy went from 202/300 to 215/300 and wrong proposals from 38/162 to 32/163. The older results should not substitute for new blind evaluation.

| D + E | Correct | Correct preview available | Total |
|---|---:|---:|---:|
| Individual changes | 31 | 36 | 40 |
| Group changes | 19 | 29 | 40 |
| Exceptions | 10 | 13 | 16 |
| Multi-step | 8 | 12 | 30 |
| Lookups | 14 | 16 | 24 |
| Clarifications | 7 | 20 | 20 |
| No action | 23 | 28 | 30 |

There were 42 selection errors and 46 requests where no proposal was correct. Multi-step requests account for 18 missing answers. A future study should evaluate clause decomposition and reference resolution on new calendars. Clarifications are a separate ranking problem because all 20 had a correct preview available. No model was retuned on these results.

### Replay

The local run folder is `/mnt/data/lenh-thu/agent/v8/rank10`. The primary checkpoint is `dual16.json`. The selection manifest and aggregate held-out results are in `frozen/`. In addition to the existing inference environment, training used SciPy 1.18.1. From the experiment directory, set RUN to that run folder, BINARY to a Rust test executable, and OUT to a fresh directory. Each training folder must contain calendar.jsonl and train.jsonl. Each evaluation folder uses calendar.jsonl and test.jsonl. The runner checks pack order, asset hashes and beam width before evaluating. It writes aggregate counts only.

```sh
python -m unittest test_ranker test_bench test_diversify
python rank_experiment.py "$BINARY" "$OUT/model.json" \
  --packs "$RUN/../mean3/pack-1" "$RUN/../contrast/pack-3" \
  --train "$RUN/grounded" "$RUN/ground2" "$RUN/ground3" --width 16 --risk 9 --penalty 10
python rank_experiment.py "$BINARY" "$OUT/dev.json" \
  --packs "$RUN/../mean3/pack-1" "$RUN/../contrast/pack-3" \
  --evaluate "$RUN/../dev-c" --checkpoint "$OUT/model.json" --width 16
```

## Contextual clause decomposition

The preselected policy reached **128/200 (64%)** on two new synthetic calendars F and G. It resolved 10/30 multi-step requests. The previous ranker reached 126/200 and 8/30 on those same calendars. The gain is small and a control using the new encoder without local re-reading matched the primary score. The results do not establish a benefit from re-reading alone.

### Protocol

Three bounded continuations of multilingual E5-small started from the same averaged checkpoint. Each used seed 37, batch 32, two epochs, a 180-second cap, 2,000 generated examples per epoch and encoder learning rate 0.000012. The control used 10,494 source rows. The second run also trained on the individual spans aligned to steps in multi-step examples. The third added 280 independently annotated requests, including corrections and withdrawals. Each run exported epoch 2. Only development scores informed selection.

The specialist uses learned split scores to consider up to four boundary hypotheses within four log-score units of the best. For up to three clauses it blends 45% local and 55% whole-message representations and restarts span decoding in each clause. The original offsets preserve names and spacing. Rust tracks the last referenced objects separately from a proposed time window. A request referring to an exam after study planning needs a unique exam anchor. A reference with conflicting constraints on a newly created task asks for clarification.

Two rankers use 16 readings per encoder, a shared contrastive encoder and the same 500 annotated training requests as before. Risk stays at 9. The whole-message ranker uses penalty 10 and the specialist uses 3. The primary policy takes the specialist's complete plan for multi-step predictions unless the whole-message plan contains a refusal or no action. Otherwise it keeps the whole-message plan. This policy never reads a test group, a list of conjunctions or a vocabulary of test objects.

The selected policy, code, assets, binaries and evaluation files were hashed before scoring. The initial duplicate check stopped before scoring due to a historical directory path. The corrected manifest retained all previous hashes. F and G each contain 100 requests on separate calendars. No normalized text matched the saved training snapshots, development sets, earlier evaluations or another case in this pair. This check cannot exclude shared phrasing or transient augmentation.

| Frozen method | F | G | Chains /30 | Wrong changes / proposals |
|---|---:|---:|---:|---:|
| Previous two-pack ranker | 64 | 62 | 8 | 33 / 108 |
| Whole-message ranker with revised Rust | 64 | 62 | 8 | 33 / 108 |
| Expanded encoder, ordinary decoding and refitted ranker | 65 | 63 | 10 | 33 / 110 |
| Specialist with local re-reading | 66 | 62 | 10 | 32 / 109 |
| **Preselected routing policy** | **65** | **63** | **10** | **32 / 109** |

Compared with whole-message previews, routing changed six results, correcting two and losing no previously correct result. It proposed a change on one no-action request. On development data the previous ranker scored 177/200 and 26/30 chains, and routing scored 178/200 and 28/30. Historical replay on A–E went from 327/500 to 332/500. Both full host test executables matched the optimized harness on aggregate development metrics for dev-c.

A post-score audit counted the availability of correct effects across all three readers. This uses answers only to diagnose coverage. It cannot choose a plan at inference time.

| F + G | Correct | Complete option available | Total |
|---|---:|---:|---:|
| Individual changes | 32 | 37 | 40 |
| Group changes | 27 | 30 | 40 |
| Exceptions | 8 | 11 | 16 |
| Multi-step | 10 | 14 | 30 |
| Lookups | 15 | 19 | 24 |
| Clarifications | 10 | 17 | 20 |
| No action | 26 | 29 | 30 |
| Total | 128 | 157 | 200 |

Of 72 errors, 29 had a correct alternative. Of the other 43, 12 contained every expected effect somewhere in the alternatives and 31 lacked at least one. For chains the same breakdown is 4, 4 and 12. Isolated effects can conflict and cannot safely be combined without checking the complete plan. Even perfect selection among current previews falls 24 requests short of the 181 needed to exceed 90%. A useful next experiment would supervise object selection and references for each clause before scoring the complete plan, with new independent calendars for evaluation.

### Replay

Set RUN to `/mnt/data/lenh-thu/agent/v8/clauses11`, SPLIT to a calendar directory, BINARY to the Rust test executable and OUT to a fresh directory. The run folder contains training commands and metrics in `control`, `segmented` and `expanded`. The scoring manifest and aggregate results are under `scored`, with development comparisons in `verified` and historical replay under `repeat`.

```sh
python -m unittest discover
python compare_clauses.py "$BINARY" "$OUT/metrics.json" --split "$SPLIT" \
  --packs "$RUN/../mean3/pack-1" "$RUN/../contrast/pack-3" "$RUN/expanded/pack-2" \
  --models "$RUN/baseline/model.json" "$RUN/decomposed/model.json"
```

## Learning from intermediate calendar states

This experiment trains on steps in three ways.

1. Each step can read the previous span of the same message. A 40 × 768 linear map, initialized at zero, adds the previous mean and maximum pooled E5 features to the current action, kind and flag logits. The first step and existing encoders without this matrix use the original computation. The model never carries the previous user's data or predictions between requests.
2. The Rust test planner previews each prefix from a private snapshot. Later selections can see updated dates, hours, rooms and completion flags. Deleted objects are excluded from selection and cannot be the target of a subsequent reference. Newly proposed tasks still have limited reference support. This is a partial simulation and cannot answer every query about the hypothetical calendar.
3. The ranker learns from intermediate proposals consistent with a training answer. A correct prefix may cover a subset of changes to the same objects. A competing step that touches another object can supply a negative. Features include agreement on a step, alignment between the spoken name and the affected calendar objects, and whether a reference preserves its target. Only complete plans compete at evaluation. The optional name linker adds alternatives for unique fragments or initials of calendar names. It keeps the original reading and excludes destructive or broad rewrites.

The 500 training requests supplied 208 single-step annotations through strict matching against training effects. An independent writer marked 126 training requests with 212 steps. Of those requests, 97 supplied additional texts after removing overlaps, including all 76 chains. The selected encoder used 11,079 source examples. The ranker reused the three training calendars, so their scores cannot measure generalization. Three GPU runs each used the averaged multilingual E5-small checkpoint, seed 37, two epochs, batch 32, 2,000 added examples per epoch, encoder learning rate 0.000012 and a 180-second time limit. Total INT8 assets for the selected pair occupy 50,472,014 bytes, excluding the runtime and ranker.

### Development comparisons

| Change | Strict accuracy /200 |
|---|---:|
| Grounded examples, single INT8 reader | 167 |
| Add the preceding span | 167 |
| Add independently aligned training requests | 172 |
| Pair with contrastive encoder and fit the original final-result ranker | 174 |
| Add features from intermediate states | 174 |
| Add supervision from partial results | 175 |
| Add alternative calendar names | 176 |
| Add a separate missing-field classifier | 174 |

The first three rows use the single-reader simplicity policy. The other rows use both encoders with 16 plans per encoder, 45% local re-reading on the first, risk 9 and penalty 10. The selected fit had 425 informative comparison groups. The missing-field classifier used frozen E5 representations from 50 training requests and 120 fresh labeled messages. It can only revise an existing clarification. We excluded it from the primary score before opening H and I. Both full host test executables matched the small Rust harness on the development calendar dev-c.

### New blind evaluation

Two independent writers made calendars H and I with 100 requests each. The primary metric was the strict score across all 200 requests. We froze assets, binaries, input hashes, code and method selection before scoring. No normalized request matched the stored training snapshots, development texts, previous evaluations or another request on H and I. This cannot exclude semantic overlap or unseen transient training variants.

| Method | H | I | Total | Multi-step /30 | Incorrect proposals / changes |
|---|---:|---:|---:|---:|---:|
| Previous routing policy with its original planner | 61 | 63 | 124 | 15 | 32 / 111 |
| New encoder pair, final-result ranking only | 63 | 59 | 122 | 14 | 30 / 108 |
| **Preselected step ranker with name linking** | **62** | **61** | **123** | **14** | **33 / 113** |
| Step ranker plus optional clarification model | 62 | 64 | 126 | 14 | 33 / 113 |

The selected approach **did not beat the previous policy**. It suggested a change on three of 30 no-action requests. Adding the optional classifier improved exact clarification from 8/20 to 11/20 here, reversing the development trend. It leaves every change proposal untouched. The selected pair had a complete correct option on 159/200 requests. Of 77 errors, 36 arose during selection and 41 lacked a correct option. On multi-step requests the corresponding numbers were 6 and 10. Even perfect ranking would require 22 more requests with a correct option to exceed 90%.

Separately, passing the 126 independently annotated **training** programs directly to the Rust preview produced 85 exact results, including 50/76 in the chain group. This checks the combination of annotation quality, available operations, planner and scoring. It cannot isolate the planner or measure generalization. Examples of unresolved problems include numeric scope, copying the time of a previous object, spoken durations and exact title scoring when accents are absent. Before another encoder round, build paired intermediate-state and final-effect annotations on varied calendars, validate their execution independently and measure how often a specific step first loses the correct target.

### Reproduction

Set RUN to `/mnt/data/lenh-thu/agent/v8/steps12`, BINARY to the Rust test executable, SPLIT to the input calendar folder and OUT to a fresh output folder. The local folder retains encoder training commands, seeds, checkpoints and results in `ground`, `context`, and `aligned`. The final ranking checkpoints are under `final-dev`, question classifiers under `questions`, and the evaluation manifest and metrics under `sealed`. For the primary result read the `ranked` field. The optional `refined` field is a secondary comparison. Correct-option coverage counts complete plans before clarification refinement.

```sh
python -m unittest discover
python rank_experiment.py "$BINARY" "$OUT/metrics.json" \
  --packs "$RUN/aligned/pack-2" "$RUN/../contrast/pack-3" \
  --clause-weights 0.45 -1 --width 16 --steps --link \
  --checkpoint "$RUN/final-dev/steps.json" --evaluate "$SPLIT" \
  --questions "$RUN/questions/extra.json"
```

## Richer execution and realistic requests

The frozen policy reached **167/200 (83.5%, 95% interval 78–88%)** on two sealed calendars J and K. The previous step ranker reached 128/200 (64%) on the same requests. The new policy corrected 41 of its results and lost two. A complete correct plan was among the first three choices for 180/200 requests and anywhere in the list for 181/200. The target of more than 90% on the first choice was not reached.

### What changed

1. The Rust planner covers more of the language: several tasks in one request, days and hours carried over from the previous step, weekdays counted from a day just mentioned, practice rooms, whole kinds as exclusions, the last class of each course and old values that narrow a change. The rules use the calendar and general Vietnamese time expressions. None names a test request or a test object. Given the 126 annotated training programs from the previous section, it now reproduces 118 instead of 85. Those requests guided its rules, so this is not a measure of generalization. Separately, a large general model that saw only the requests and calendars of H and I scored 199/200, so the strict metric itself does not prevent 90%.
2. The readers learned 1,350 new requests on nine calendars, N to V. Each calendar had its own writer, and the requests are longer and more casual than A to K. Their steps were marked by hand.
3. The linear ranker was fitted on 2,250 requests, each read by encoders that had not learned that sentence (penalty 3, risk 1.5).

### Results

| Sealed set | Previous | New | Wrong proposals / changes, previous | New | First three choices |
|---|---:|---:|---:|---:|---:|
| J | 71 | 83 | 18 / 58 | 11 / 62 | 91 |
| K | 57 | 84 | 17 / 49 | 10 / 63 | 89 |
| **Total /200** | **128** | **167** | **35 / 107** | **21 / 125** | **180** |

| J + K group | Correct | Total |
|---|---:|---:|
| Individual changes | 34 | 40 |
| Group changes | 35 | 40 |
| Exceptions | 12 | 16 |
| Multi-step | 21 | 30 |
| Lookups | 21 | 24 |
| Clarifications | 15 | 20 |
| No action | 29 | 30 |

Of 33 errors, 14 had a correct plan elsewhere in the list and 19 did not. Seven of those 19 were multi-step requests. In seven errors only the wording of a new title differed, such as “Đi cắt tóc” instead of “Cắt tóc”.

Requests like N to V are harder. On 900 of them (Q to V), readers that had not seen those sets and a ranker cross-validated by set reached 635 (70.6%), against 463 (51.4%) for the previous policy. Planner rules were adjusted after these sets were first read, but on T, U and V the first look gave 315/450 (70.0%). Adding 450 such requests to training gained about three points there.

Everything was hashed before J and K were opened, and they were scored once. One normalized J request also appears in the training texts. Both policies answered it correctly. The strict metric now merges several changes to one object before comparing. This changes no result on J or K. All calendars are synthetic, each has one writer, and the expected answers had no second reader. J and K are now used up.

Larger E5-base encoders, four readers instead of two, averaged encoders and a pairwise ranker gave no gain on development data and were dropped.

### Reproduction

The run folder is `/mnt/data/lenh-thu/agent/v8/exec13`. `final.sh` trains and exports the readers, `fitfinal.py` fits the ranker, `choose_new.py` and `choose_old.py` produce the plans and `score.py` scores them. `sealed/` holds the hashes, dumps and results.

## Teaching with automatically marked requests

This tested whether 1,500 more everyday requests help when nobody marks their steps by hand. Ten new calendars with 150 requests each came with expected effects. For each request, the current readers proposed readings, and one was kept only if running it gave the expected effects, it used every calendar name and figure in the sentence, and it scored close to the readers' best. That marked 1,075 requests.

The filter was checked on the hardest hand-marked requests of N to V by running both versions on shuffled calendars. Before the last, stricter score limit, 52 of 68 readings always did the same as the hand-marked steps. Repairing a reading until it gave the right effects was dropped: under half of those meant the same thing.

| Strict, 1,500 requests, two folds | Before | After |
|---|---:|---:|
| Correct | 1,075 (71.7%) | 1,079 (71.9%) |
| Correct plan offered | 1,232 | 1,236 |

It fixed 24 and lost 20 (p = 0.65), so it gave no measurable gain. Each fold taught on five sets and was scored on the other five with the ranker unchanged. Refitting the ranker on the new sets moved at most one answer in 750. The likely reason is that automatic marking keeps what the readers already understand. The planned step to 5,000 requests was not taken, and four new sealed sets stay unopened.

Two other limits showed up. On N to V, marked steps give the expected effects in 1,223 of 1,349 requests (90.7%), so even perfect reading would stop near there without a better planner. And on the new sets the right answer is first in 71.7% but within the first three in 1,208 (80.5%).

One of the requests made the planner recurse forever on a named thing at night (“đêm 17”). That is fixed and tested.

The run folder is `/mnt/data/lenh-thu/agent/v8/teach14`: `search14.py` marks requests, `same14.py` compares two plans, `teach.sh` trains and `see14.py` scores.

## Next decision

Start with read-only lookups and editable previews for single changes in an internal trial. Show the resolved object, old and new values and a confirmation button. Ask for the missing field when interpretations conflict. Keep deletes, recurring changes and multi-step edits out of the trial. Check the original object again before saving. Collect opt-in correction categories and evaluate on new calendars, similar titles, negation, missing fields and real speech transcripts before expanding scope. Track wrong proposals alongside coverage, clarify rate and exact effect accuracy.
