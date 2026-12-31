"""Bounded, contextual re-reading of predicted clauses in calendar requests."""

import heapq
from functools import lru_cache

import numpy as np

from compact import Reader, combine, fields_for, log_probs


class ClauseReader(Reader):
    def __init__(self, *args, local_weight=0.5, margin=4.0, **kwargs):
        super().__init__(*args, **kwargs)
        if not 0 <= local_weight <= 1 or not 0 <= margin <= 20:
            raise ValueError("Invalid interpolation or split margin")
        self.local_weight = local_weight
        self.margin = margin

    def decode(self, words, marks, w, k):
        # Bound both CPU work and the number of speculative boundaries.
        cuts = [(0.0, [0])]
        for i, (no, yes) in enumerate(log_probs(self.project(w, "cut"))[1:], 1):
            cuts = combine(cuts, [(float(no), []), (float(yes), [i])], min(k, 4))
        if len(cuts[0][1]) > 3 or not any(
            1 < len(s) <= 3 and cuts[0][0] - score <= self.margin for score, s in cuts
        ):
            return super().decode(words, marks, w, k)

        @lru_cache(None)
        def segment(a, b, previous):
            vector = w[a:b]
            if self.local_weight and (a or b < len(words)):
                local = self.encode(words[a:b], marks[a:b])
                if local is not None:
                    vector = (
                        1 - self.local_weight
                    ) * vector + self.local_weight * local
            # BIO decoding restarts here. A name cannot continue across two actions.
            tags = log_probs(self.project(vector, "tag"))
            slots = [
                (s, fields_for(words[a:b], path)) for s, path in self.paths(tags, k)
            ]
            heads = self.heads(
                vector, k, w[previous:a] if previous is not None else None
            )
            return heapq.nlargest(
                k, ((s + t, [" ".join(h) + fs]) for s, h in heads for t, fs in slots)
            )

        proposals = {}
        for score, starts in cuts:
            if cuts[0][0] - score > self.margin or len(starts) > 3:
                continue
            partial = [(score, [])]
            previous = None
            for a, b in zip(starts, starts[1:] + [len(words)], strict=True):
                partial = combine(partial, segment(a, b, previous), k)
                previous = a
            for value, steps in partial:
                plan = " ; ".join(steps)
                proposals[plan] = max(proposals.get(plan, -np.inf), value)
        return heapq.nlargest(k, ((v, p) for p, v in proposals.items()))
