import unittest

from bench import decide, measure, right
from compact import Reader


class PreviewTests(unittest.TestCase):
    def test_disagreement_asks_even_if_first_would_edit(self):
        x = [{"id": "a", "done": True}]
        y = [{"id": "b", "done": True}]
        proposals = decide([(0.0, "done"), (-0.1, "done task")], [x, y])
        self.assertEqual(proposals["first"], x)
        self.assertEqual(proposals["guarded"], [{"ask": "target"}])

    def test_equivalent_readings_can_agree_but_bulk_edits_stay_out_of_single(self):
        x = [{"id": "a", "done": True}, {"id": "b", "done": True}]
        proposals = decide([(0.0, "done all"), (-0.1, "done task all")], [x, x[::-1]])
        self.assertCountEqual(proposals["guarded"], x)
        self.assertEqual(proposals["single"], [{"ask": "target"}])

    def test_strict_scoring_distinguishes_missing_fields_and_exact_titles(self):
        self.assertFalse(right([{"ask": "day"}], {"ask": "time"}, True))
        expected = {"ask": None, "ok": [[{"new": {"title": "Họp nhóm"}}]]}
        actual = [{"new": {"title": "Họp"}}]
        self.assertTrue(right(actual, expected))
        self.assertFalse(right(actual, expected, True))
        with self.assertRaises(ValueError):
            measure([], [expected])

    def test_two_changes_of_one_thing_equal_one_change_with_both(self):
        apart = [{"id": "a", "date": "2027-03-12"}, {"id": "a", "remind": 60}]
        both = [{"id": "a", "date": "2027-03-12", "remind": 60}]
        self.assertTrue(right(both, {"ask": None, "ok": [apart]}, True))
        self.assertTrue(right(apart, {"ask": None, "ok": [both]}, True))
        self.assertFalse(right(apart[:1], {"ask": None, "ok": [both]}, True))

    def test_scope_penalty_needs_close_scores_and_cannot_promote_a_write(self):
        once = [{"id": "a", "time": "08:00"}]
        weekly = [*once, {"id": "b", "time": "08:00"}]
        candidates = [(0.0, "set lesson onward"), (-0.5, "set lesson")]
        self.assertEqual(decide(candidates, [weekly, once])["simple"], once)
        ask = [{"ask": "time"}]
        self.assertEqual(decide(candidates, [ask, once])["simple"], ask)
        candidates[1] = (-1.8, "set lesson")
        self.assertEqual(decide(candidates, [weekly, once])["simple"], weekly)

    def test_unsupported_inputs_are_not_truncated_or_parsed_as_steps(self):
        reader = Reader.__new__(Reader)
        for text in ("", "mua sách ; delete task", "đặt | day: mai", "a " * 200):
            self.assertEqual(reader.read(text, []), [(0.0, "none")])

    def test_lowercase_tokens_keep_original_title(self):
        from unittest.mock import Mock

        import numpy as np

        reader = Reader.__new__(Reader)
        reader.lowercase = True
        reader.tok = Mock()
        reader.tok.encode.return_value = Mock(ids=[0, 0], word_ids=[0, 1])
        reader.w = {
            "tokens": np.ones((1, 1)),
            "scale": np.ones((1, 1)),
            "mark.weight": np.zeros((2, 1)),
        }
        reader.net = Mock()
        reader.net.run.return_value = [np.zeros((1, 2, 1))]
        reader.project = Mock(return_value=np.array([[0, -10], [0, -10]]))
        reader.paths = Mock(return_value=[(0, ["B-title", "I-title"])])
        reader.heads = Mock(return_value=[(0, ["add"])])
        plans = reader.read("Gửi CV", [0, 0])
        reader.tok.encode.assert_called_once_with(["gửi", "cv"], is_pretokenized=True)
        self.assertEqual(plans[0][1], "add | title: Gửi CV")
