from unittest import TestCase
from academic import admissions, curricula, dates, document, merge

BASE = "https://math.hcmus.edu.vn/"
DRIVE = "https://drive.google.com/file/d/abcdefghijk/view"


class AcademicTests(TestCase):
    def test_faculty_links_require_an_unambiguous_year(self):
        html = f'<a href="{DRIVE}?usp=sharing"><b>2026</b></a><a href="{DRIVE}">2024, 2025</a>'
        self.assertEqual(list(curricula("math", html, BASE, "Toán tin", "tcta")),
                         [("Toán tin", "tcta", 2026, DRIVE)])
        self.assertIsNone(document("https://math.hcmus.edu.vn.example.org/doc.pdf", BASE))
        self.assertIsNone(document("https://drive.google.com/drive/folders/123", BASE))

    def test_ambiguous_or_missing_links_do_not_erase_previous_data(self):
        key = ("Toán học", "chuan", 2024)
        data = {"curricula": [[*key, DRIVE]]}
        merge(data, [(*key, "a"), (*key, "b")])
        merge(data, [])
        self.assertEqual(data["curricula"], [[*key, DRIVE]])
        merge(data, [(*key, "new")])
        self.assertEqual(data["curricula"], [[*key, "new"]])

    def test_group_is_matched_by_faculty_not_position(self):
        html = """<ul><li><a href="/a">Ngành Hóa học</a></li>
        <li><a href="/b">Ngành Hóa dược (Chương trình tăng cường tiếng Anh)</a></li>
        <li><a href="/c">Ngành Khác (dự kiến)</a></li></ul>
        <ul><li><a href="/d">Ngành Chưa rõ khoa</a></li></ul>"""
        self.assertEqual(list(admissions(html)), [("hoa", "Hóa học", "chuan"), ("hoa", "Hóa dược", "tcta")])

    def test_plan_requires_complete_matching_year_and_week(self):
        text = """1/26-27  1  28/09/2026 03/10/2026
        2/26-27 1 04/01/2027 09/01/2027
        3/26-27 1 10/05/2027 15/05/2027"""
        self.assertEqual(dates(text, 2026, "project"), ["2026-09-28", "2027-01-04", "2027-05-10"])
        self.assertIsNone(dates(text, 2025, "project"))
        self.assertIsNone(dates(text, 2026, "standard"))
        self.assertIsNone(dates(text.replace("09/01", "02/01"), 2026, "project"))

    def test_regular_ocr_ignores_registration_and_exams(self):
        text = """24/08/2026 30/08/2026 ĐKHP HKI
        14/09/2026 | 20/09/2026 | Bắt đầu HKI
        28/09/2026 | 04/10/2026 Bắt đầu HKI
        22/02/2027 28/02/2027 Bắt đầu HK2
        12/07/2027 18/07/2027 Bắt đầu HK HÈ"""
        self.assertEqual(dates(text, 2026, "standard"), ["2026-09-14", "2027-02-22", "2027-07-12"])
        self.assertIsNone(dates(text.replace("Bắt đầu HK2", "Thi HK2"), 2026, "standard"))

    def test_similar_department_programs_are_not_interchanged(self):
        base = "https://fetel.hcmus.edu.vn/"
        html = """<a href="/TKVM-2024.pdf">Chương trình đào tạo Khóa tuyển 2024</a>
                  <a href="/khoa-24.pdf">Chương trình đào tạo Khóa tuyển 2024</a>"""
        rows = list(curricula("fetel", html, base, "Kỹ thuật điện tử – viễn thông", "chuan"))
        self.assertEqual([row[3] for row in rows], [base + "khoa-24.pdf"])

    def test_materials_track_is_in_filename(self):
        base = "https://mst.hcmus.edu.vn/"
        html = """<a href="/CNVL_K26_CNTN.pdf">1. Khoá 2026</a>
                  <a href="/CNVL_K26_DKD.pdf">1. Khoá 2026</a>"""
        rows = list(curricula("mst", html, base, None, None))
        self.assertEqual([row[:3] for row in rows],
                         [("Công nghệ vật liệu", "tainang", 2026), ("Công nghệ vật liệu", "tcta", 2026)])
