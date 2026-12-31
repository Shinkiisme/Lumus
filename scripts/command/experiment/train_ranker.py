"""Fit a regularized listwise ranker on annotated training calendars."""

import numpy as np
from scipy.optimize import minimize
from scipy.special import softmax

from bench import card, right


def fit(rows, penalty, risk):
    """Maximize total probability of any correct reading per request.

    A group with no good alternative cannot teach a ranker which to pick.
    Keep such groups in all evaluations. Weight incorrect edits by risk.
    """
    if not (np.isfinite(risk) and risk >= 1 and np.isfinite(penalty) and penalty > 0):
        raise ValueError("Expected risk >= 1 and positive penalty")
    groups = []
    for readings, previews, row in rows:
        good = [right(previews[p], row, True) for p, _ in readings]
        if any(good) and not all(good):
            groups.append(
                [
                    (f, ok, card(previews[p]))
                    for (p, f), ok in zip(readings, good, strict=True)
                ]
            )
    if not groups:
        raise ValueError("No requests with both correct and incorrect choices")
    names = sorted({k for g in groups for f, _, _ in g for k in f})
    n, k = len(groups), max(map(len, groups))
    x = np.zeros((n, k, len(names)))
    pos = np.full((n, k), -np.inf)
    mask = pos.copy()
    for j, g in enumerate(groups):
        for i, (f, ok, edit) in enumerate(g):
            x[j, i] = [f.get(name, 0) for name in names]
            mask[j, i] = np.log(risk) if not ok and edit else 0
            if ok:
                pos[j, i] = 0
    x = x.reshape(n * k, -1)

    def objective(w):
        scores = (x @ w).reshape(n, k)
        value = np.logaddexp.reduce(scores + mask, axis=1) - np.logaddexp.reduce(
            scores + pos, axis=1
        )
        diff = softmax(scores + mask, axis=1) - softmax(scores + pos, axis=1)
        return value.sum() + penalty * 0.5 * (w @ w), diff.ravel() @ x + penalty * w

    result = minimize(objective, np.zeros(x.shape[1]), method="L-BFGS-B", jac=True)
    if not result.success:
        raise RuntimeError(result.message)
    return {
        "weights": dict(zip(names, result.x, strict=True)),
        "groups": n,
        "loss": float(result.fun),
        "risk": risk,
        "penalty": penalty,
    }
