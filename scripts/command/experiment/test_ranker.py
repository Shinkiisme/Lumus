import time
import unittest

from rank_experiment import evaluate
from ranker import choose, effect_key, features
from train_ranker import fit


class RankingTests(unittest.TestCase):
    def setUp(self):
        self.calendar = [
            {"id": "u", "title": "Rửa xe"},
            {"id": "v", "title": "Đi chợ"},
        ]
        self.text = "rửa xe xong rồi"
        self.a, self.b = "done task", "done | item: rửa xe"
        self.beams = [[(0.0, self.a), (-0.4, self.b)]]
        self.previews = {
            self.a: [{"id": "v", "done": True}],
            self.b: [{"id": "u", "done": True}],
        }
        self.row = {"group": "one", "ask": None, "ok": [self.previews[self.b]]}

    def readings(self):
        return list(features(self.text, self.calendar, self.beams, self.previews))

    def test_labels_do_not_change_choices_or_oracle_counts_as_actual(self):
        def score(row):
            return evaluate(
                {},
                [
                    (
                        self.readings(),
                        self.previews,
                        row,
                        self.beams,
                        time.perf_counter(),
                    )
                ],
            )

        wrong = score(self.row)
        self.assertEqual(wrong["covered"], 1)
        self.assertEqual(wrong["ranked"]["strict"], 0)
        other = score({**self.row, "ok": [self.previews[self.a]]})
        self.assertEqual(other["ranked"]["strict"], 1)

    def test_target_coverage_generalizes_to_new_ids_and_titles(self):
        examples = [(self.readings(), self.previews, self.row)]
        model = fit(examples, penalty=1, risk=1)
        self.calendar[0] = {"id": "other", "title": "Mua sách"}
        self.text = "mua sach rồi"
        self.previews[self.b][0]["id"] = "other"
        self.beams = [[(0.0, self.a), (0.0, "done | item: mua sách")]]
        self.previews["done | item: mua sách"] = self.previews.pop(self.b)
        self.assertEqual(
            choose(model["weights"], self.readings()), "done | item: mua sách"
        )

    def test_identical_effects_pool_across_names_and_id_order(self):
        self.assertEqual(
            effect_key([{"show": ["x", "y"]}]), effect_key([{"show": ["y", "x"]}])
        )
        self.previews[self.a] = self.previews[self.b]
        for _, values in self.readings():
            self.assertAlmostEqual(values["b0.prob"], 1)
        with self.assertRaises(ValueError):
            fit([(self.readings(), self.previews, self.row)], penalty=1, risk=1)

    def test_nonaction_is_an_eligible_outcome(self):
        self.previews["none"] = []
        self.beams.append([(0.0, "none")])
        self.assertEqual(choose({"none": 1}, self.readings()), "none")
        with self.assertRaises(ValueError):
            fit([], penalty=1, risk=0)
