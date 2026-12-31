import unittest

from diversify import paraphrases, render


class AugmentationTests(unittest.TestCase):
    def test_step_offsets_and_repeated_names(self):
        first = "nghỉ Văn học "
        text = first + "nhắc Văn học mai"
        row = (
            "train",
            text,
            [
                (["off"], [("course", "Văn học")]),
                (["remind"], [("course", "Văn học"), ("when", "mai")]),
            ],
            [0, len(first)],
        )
        result = render(row, lambda key, v: "B" if key == "course" else v)
        self.assertEqual(
            result, "off + remind\tnghỉ [course:B] || nhắc [course:B] [when:mai]"
        )
        with self.assertRaises(ValueError):
            render((*row[:3], [0, 4]), lambda _, v: v)

    def test_deterministic_and_keeps_time_spans(self):
        steps = [(["set", "lesson"], [("course", "Văn học"), ("time", "10h")])]
        rows = [("train", "Văn học sang 10h", steps, [0])]
        examples = list(paraphrases(rows, 17))
        self.assertEqual(examples, list(paraphrases(rows, 17)))
        self.assertIn("[time:10h]", examples[0])
        self.assertIn("[course:", examples[0])
        self.assertEqual(len(set(examples)), len(examples))
