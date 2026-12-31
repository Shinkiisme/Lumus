import unittest
from unittest.mock import Mock

import numpy as np

from clauses import ClauseReader
from compact import WORD, fields_for
from compare_clauses import route


class ClauseTests(unittest.TestCase):
    def test_offset_in_second_clause_preserves_original_unicode_and_spacing(self):
        words = list(WORD.finditer("Xong rồi, nhắc nhóm  Đồ họa trước 1h"))
        self.assertEqual(
            fields_for(words[4:], ["B-item", "I-item", "I-item", "O", "B-before"]),
            " | item: nhóm  Đồ họa | before: 1h",
        )

    def test_split_uses_learned_boundary_and_keeps_each_span(self):
        reader = ClauseReader.__new__(ClauseReader)
        reader.margin = 4
        reader.local_weight = 0.5

        def encode(tokens, marks):
            return np.array(marks, dtype=float)[:, None]

        reader.encode = Mock(side_effect=encode)

        def project(matrix, key):
            if key == "cut":
                return np.array([[0, -10], [0, -10], [0, 10], [0, -10]])
            return np.zeros((len(matrix), 2))

        reader.project = project
        reader.paths = Mock(
            side_effect=[[(0, ["O", "B-item"])], [(0, ["O", "B-before"])]]
        )
        reader.heads = Mock(side_effect=[[(0, ["done"])], [(0, ["remind", "it"])]])
        self.assertEqual(
            reader.read("xong Lab nhắc 2h", [0, 3, 0, 0])[0][1],
            "done | item: Lab ; remind it | before: 2h",
        )
        self.assertEqual(
            [call.args[1] for call in reader.encode.call_args_list],
            [[0, 3, 0, 0], [0, 3], [0, 0]],
        )

    def test_fallback_keeps_the_original_proposal_for_single_actions(self):
        self.assertEqual(route("none", "delete task"), "none")
        two = "add | title: A ; remind it | before: 2h"
        self.assertEqual(route("add | title: A", two), two)
        for head in ("none", "cannot", "show ; none"):
            self.assertEqual(route(head, two), head)

    def test_unsupported_text_is_never_split_into_edits(self):
        reader = ClauseReader.__new__(ClauseReader)
        for text in ("", "a ; delete task", "tạo | title: X", "a " * 127):
            self.assertEqual(reader.read(text, []), [(0.0, "none")])
