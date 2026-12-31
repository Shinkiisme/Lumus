import unittest
from unittest.mock import patch

import numpy as np

from clarification import FIELDS, fit_questions, refine
from compact import Reader
from rank_experiment import observe
from steps import linked_beams, prefix_rows, step_features, subset


class StepTests(unittest.TestCase):
    def setUp(self):
        self.calendar = [
            {"id": "a", "kind": "task", "title": "Đổi bằng lái"},
            {"id": "b", "kind": "task", "title": "Gửi hồ sơ"},
        ]
        self.first = "set task | item: bằng lái | time: 15h"
        self.wrong = "set task | item: hồ sơ | time: 15h"
        self.rest = " ; remind it | before: 2h"
        self.plan = self.first + self.rest
        self.other = self.wrong + self.rest
        self.beams = [[(0.0, self.plan), (-1.0, self.other)]]
        self.previews = {
            self.first: [{"id": "a", "time": "15:00"}],
            self.wrong: [{"id": "b", "time": "15:00"}],
            self.plan: [{"id": "a", "time": "15:00", "remind": 120}],
            self.other: [{"id": "b", "time": "15:00", "remind": 120}],
        }
        self.row = {
            "text": "dời bằng lái sang 15h rồi nhắc trước 2h",
            "ask": None,
            "ok": [self.previews[self.plan]],
        }

    def test_names_are_resolved_from_calendar_and_ambiguous_names_stay_unchanged(self):
        alt = linked_beams(self.calendar, self.beams)[0]
        self.assertEqual(alt[2][1], self.plan.replace("bằng lái", "Đổi bằng lái"))
        for name in ("Thi bằng lái", "Bằng lái | time: 8h", "Bằng lái ; delete task"):
            cal = [{"id": "c", "title": name}]
            if "8h" not in name and "delete" not in name:
                cal += self.calendar
            self.assertEqual(
                linked_beams(cal, [self.beams[0][:1]])[0], self.beams[0][:1]
            )

    def test_never_rebind_exclusions_deletes_and_explicit_references(self):
        for head in ("delete task", "remind it", "done all", "set task | xitem: hồ sơ"):
            beam = [[(0.0, head + " | item: bằng lái")]]
            self.assertEqual(linked_beams(self.calendar, beam), beam)

    def test_prefix_checks_target_fields_and_multiplicity(self):
        self.assertTrue(subset(self.previews[self.first], self.previews[self.plan]))
        self.assertFalse(subset(self.previews[self.wrong], self.previews[self.plan]))
        self.assertFalse(
            subset(self.previews[self.first] * 2, self.previews[self.plan])
        )
        self.assertFalse(
            subset([{"id": "a", "time": "14:00"}], self.previews[self.plan])
        )
        self.assertFalse(subset([], self.previews[self.plan]))
        self.assertTrue(
            subset(
                [{"new": {"title": "A", "remind": None}}],
                [{"new": {"title": "A", "remind": 10}}],
            )
        )

    def test_partial_supervision_cannot_inflate_evaluation(self):
        args = (self.row["text"], self.calendar, self.beams, self.previews)
        rows = list(prefix_rows(*args, self.row))
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0][2]["ok"], [self.previews[self.first]])
        self.assertGreater(dict(step_features(*args))[self.plan]["local.reference"], 0)
        for training in (False, True):
            with patch(
                "rank_experiment.preview_stream",
                return_value=[(self.calendar, self.previews, self.row, self.beams, 0)],
            ):
                examples = list(
                    observe(None, None, None, training, None, 16, steps=True)
                )
            self.assertEqual(len(examples), 1 + training)
            self.assertEqual(set(examples[0][1]), {self.plan, self.other})

    def test_classifier_can_only_change_a_clarification(self):
        rows = [{"text": label, "ask": label} for label in FIELDS]
        with patch(
            "clarification.vector",
            side_effect=lambda reader, text: np.eye(4)[FIELDS.index(text)],
        ):
            model = fit_questions(None, rows)
            self.assertNotIn("text", model)
            for label in FIELDS:
                self.assertEqual(
                    refine(None, model, label, [{"ask": "what"}]), [{"ask": label}]
                )
        for effects in (
            [],
            [{"show": ["a"]}],
            [{"id": "a", "done": True}],
            [{"ask": "unknown"}],
        ):
            self.assertIs(refine(None, model, "text", effects), effects)
        self.assertEqual(refine(None, model, "", [{"ask": "day"}]), [{"ask": "day"}])

    def test_acronyms_come_from_each_calendar(self):
        query = [[(0.0, "show exam | label: pk")]]
        a = {"name": "Phụ khảo"}
        b = {"name": "Phúc khảo"}
        self.assertEqual(
            linked_beams([a], query)[0][1][1], "show exam | label: Phụ khảo"
        )
        self.assertEqual(linked_beams([a, b], query), query)

    def test_a_speculative_split_is_not_a_training_target(self):
        beams = [[(1.0, self.first), *self.beams[0]]]
        self.assertEqual(
            list(
                prefix_rows(
                    self.row["text"], self.calendar, beams, self.previews, self.row
                )
            ),
            [],
        )

    def test_preceding_step_contributes_only_with_trained_weights(self):
        reader = Reader.__new__(Reader)
        reader.labels = {"ops": ["show", "remind"], "kinds": ["-"], "flags": ["it"]}
        reader.project = lambda x, key: (
            np.array([1.0, 0.0]) if key == "op" else np.array([-1.0])
        )
        reader.w = {}
        span = np.ones((2, 1))
        original = reader.heads(span, 1)
        self.assertEqual(original, reader.heads(span, 1, span))
        reader.w["prev.weight"] = np.array([[0, 0], [2, 2], [0, 0], [2, 2]])
        self.assertEqual(reader.heads(span, 1), original)
        self.assertEqual(reader.heads(span, 1, span)[0][1], ["remind", "it"])
