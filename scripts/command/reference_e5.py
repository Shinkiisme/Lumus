"""Generate CPU parity cases on an empty synthetic calendar using the round 13 code."""
import json
from pathlib import Path
import sys
from compact import Reader, WORD
from clauses import ClauseReader

root = Path(sys.argv[1])
readers = [ClauseReader(root / "h1/pack", lowercase=True, local_weight=.45),
           Reader(root / "h2/pack", lowercase=True)]
cases = []
for text in ["đổi phòng mạng mai qua B1-305", "xoá việc đi chợ", "mai mua sách rồi nhắc trước 30 phút",
             "mai nghỉ toán rồi đổi phòng sinh sang A3", "mở cài đặt", "đừng xoá bài này"]:
    words = WORD.findall(text)
    pieces = readers[0].tok.encode([w.lower() for w in words], is_pretokenized=True)
    marks = [0] * len(words)
    cases.append(dict(text=text, ids=pieces.ids, marks=marks,
                      starts=[pieces.word_ids.index(i) for i in range(len(words))],
                      beams=[r.read(text, marks, 16) for r in readers]))
print(json.dumps(cases, ensure_ascii=False, indent=2))
