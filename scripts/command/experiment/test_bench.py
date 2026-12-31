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

    def test_unsupported_inputs_are_not_truncated_or_parsed_as_steps(self):
        reader = Reader.__new__(Reader)
        for text in ("", "mua sách ; delete task", "đặt | day: mai", "a " * 200):
            self.assertEqual(reader.read(text, []), [(0.0, "none")])
