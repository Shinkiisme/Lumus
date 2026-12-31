from unittest import TestCase
from compare_e5 import metrics, correct


class Compare(TestCase):
    def test_whole_request(self):
        rows = [dict(first=False, top3=True, asked=True, write=True),
                dict(first=True, top3=True, asked=False, write=False)]
        self.assertEqual(metrics(rows), dict(n=2, first=1, top3=2, asked=1, writes=1, wrong_writes=1))
        expected = {"ok": [[{"id": "1", "done": True}, {"id": "2", "done": True}]], "ask": None}
        self.assertFalse(correct(expected["ok"][0][:1], expected))
        self.assertTrue(correct(expected["ok"][0][::-1], expected))
