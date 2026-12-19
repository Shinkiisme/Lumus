"""Refresh public academic metadata. No accounts or student data are used."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from datetime import date
from html import unescape
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import subprocess
import unicodedata
from urllib.parse import urljoin, urlsplit, unquote

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "apps/desktop/src/academic.json"
YEAR = date.today().year
CTDA = "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/"
SCHOOL = "https://hcmus.edu.vn/"
ADMISSIONS = "https://tuyensinh.hcmus.edu.vn/khoa-dao-tao/"
FBB = "https://fbb.hcmus.edu.vn/nganh-dao-tao/ajax/kdt_list.html"


def get(url, data=None):
    cmd = ["curl", "-fsSL", "--proto", "=https", "--max-time", "25",
           "--max-filesize", "10000000", "--user-agent", "Lumus/academic"]
    if data:
        cmd += ["-H", "X-Requested-With: XMLHttpRequest", "-d", data]
    return subprocess.check_output(cmd + [url])


def norm(s):
    s = unicodedata.normalize("NFD", unescape(s).lower().replace("đ", "d"))
    return " ".join(re.findall("[a-z0-9]+", "".join(c for c in s if not unicodedata.combining(c))))


class Anchors(HTMLParser):
    def __init__(self, html, base):
        super().__init__()
        self.base, self.rows, self.href = base, [], None
        self.feed(html)

    def handle_starttag(self, tag, attrs):
        if tag == "a":
            self.href, self.label = dict(attrs).get("href"), []

    def handle_data(self, data):
        if self.href:
            self.label.append(data)

    def handle_endtag(self, tag):
        if tag == "a" and self.href:
            self.rows.append((" ".join("".join(self.label).split()), urljoin(self.base, self.href)))
            self.href = None


def document(url, base):
    u = urlsplit(url.replace("http://www.fetel.", "https://fetel."))
    if u.scheme != "https":
        return None
    if u.netloc == "drive.google.com" and re.fullmatch(r"/file/d/[\w-]{10,128}/view", u.path, re.ASCII):
        return "https://drive.google.com" + u.path
    if u.netloc == urlsplit(base).netloc and u.path.lower().endswith(".pdf"):
        return u.geturl()
    return None


def direct_url(url):
    return re.sub(r"^https://drive\.google\.com/file/d/([\w-]+)/view$",
                  r"https://drive.usercontent.google.com/download?id=\1&export=download", url)


def pdf_header(url):
    # Several official Drive links actually serve Word documents or login HTML.
    # Read only the signature, even when the server ignores Range.
    cmd = ["curl", "-fsL", "--proto", "=https", "--max-time", "20", "--range", "0-15",
           "--max-filesize", str(96 * 1024 * 1024), direct_url(url)]
    with subprocess.Popen(cmd, stdout=subprocess.PIPE) as proc:
        return proc.stdout.read(5) == b"%PDF-"


def sources():
    for slug, name in [("toan-hoc", "Toán học"), ("toan-tin", "Toán tin"),
                       ("toan-ung-dung", "Toán ứng dụng"), ("thong-ke", "Thống kê"),
                       ("khoa-hoc-du-lieu", "Khoa học dữ liệu")]:
        for track in ("chuan", "tcta"):
            if track == "tcta" and slug in ("toan-hoc", "thong-ke"):
                continue
            yield f"math/dao-tao-dai-hoc/chuong-trinh-{track}/nganh-{slug}", name, track
    yield "math/dao-tao-dai-hoc/chuong-trinh-cntn", "Toán học", "tainang"
    yield "fetel/chuong-trinh-chinh-quy/", "Kỹ thuật điện tử – viễn thông", "chuan"
    yield "fetel/chuong-trinh-chat-luong-cao/", "Kỹ thuật điện tử – viễn thông", "tcta"
    yield "fetel/chuong-trinh-chinh-quy-thiet-ke-vi-mach/", "Thiết kế vi mạch", "chuan"
    yield "environment/nganh-khoa-hoc-moi-truong/", "Khoa học môi trường", "chuan"
    yield "environment/chuong-trinh-dao-tao-chat-luong-cao-nganh-khoa-hoc-moi-truong/", "Khoa học môi trường", "tcta"
    yield "environment/nganh-cong-nghe-ky-thuat-moi-truong/", "Công nghệ kỹ thuật môi trường", "chuan"
    yield "environment/nganh-quan-ly-tai-nguyen-moi-truong-tuyen-sinh-tu-2022/", "Quản lý tài nguyên và môi trường", "chuan"
    yield "chemistry/api/blog-posts/17251", "Hóa học", "tcta"
    yield "chemistry/api/blog-posts/22751", "Công nghệ kỹ thuật hóa học", "tcta"
    yield "fbb/40/2", "Sinh học", "tcta"
    yield "fbb/106/4", "Sinh học", "chuan"
    yield "fbb/12/1", "Công nghệ sinh học", "tcta"
    yield "fbb/73/3", "Công nghệ sinh học", "chuan"
    yield "phys/vi/dao-tao-dai-hoc", None, None
    yield "geology/dao-tao-dai-hoc", None, None
    yield "mst/dao-tao-dai-hoc/chuong-trinh-dao-tao", None, None


def track_of(text):
    for pattern, track in [("tang cuong tieng anh|chat luong cao|tcta|clc", "tcta"),
                           ("tien tien", "tientien"), ("tai nang", "tainang")]:
        if re.search(rf"\b({pattern})\b", text):
            return track
    return "chuan"


def curricula(site, html, base, major, program):
    for label, raw in Anchors(html, base).rows:
        url = document(raw, base)
        text = norm(label)
        if not url or not re.search(r"^(20\d\d$)|\b(khoa|k\d\d)\b", text):
            continue
        years = re.findall(r"\b20\d\d\b|(?<=\bk)\d\d\b", text)
        if len(years) != 1 or "thac si" in text or "tien si" in text:
            continue
        year = 2000 + int(years[0]) % 100
        name, track = major, program
        if site in ("phys", "geology"):
            if not re.search("chuong trinh da[oa] tao", text):
                continue
            candidates = [n for n in ("Vật lý học", "Công nghệ vật lý điện tử và tin học",
                          "Vật lý y khoa", "Hải dương học", "Kỹ thuật hạt nhân", "Công nghệ bán dẫn",
                          "Địa chất học", "Kỹ thuật địa chất", "Kinh tế đất đai") if norm(n) in text]
            if len(candidates) != 1:
                continue
            name, track = candidates[0], track_of(text)
        elif site == "mst":
            file = unquote(url.split("/")[-1]).upper()
            if ("KHVL" in file) == ("CNVL" in file):
                continue
            name = "Khoa học vật liệu" if "KHVL" in file else "Công nghệ vật liệu"
            track = "tainang" if "CNTN" in file else "tcta" if "DKD" in file else "chuan"
        elif site == "fetel" and "tkvm" in url.lower() and name != "Thiết kế vi mạch":
            continue
        elif site == "math" and text != str(year):
            continue
        elif site in ("fetel", "fbb", "environment") and "chuong trinh" not in text:
            continue
        if 2020 <= year <= YEAR + 1:
            yield name, track, year, url


def scan(spec):
    source, major, track = spec
    site, path = source.split("/", 1)
    base = f"https://{site}.hcmus.edu.vn/{path}"
    if site == "fbb":
        key, item = path.split("/")
        html = ""
        for page in range(1, 6):
            result = json.loads(get(FBB, f"p={page}&id={key}&item_id={item}"))
            html += result["html"]
            if f"nav_page_ct({page + 1})" not in result.get("nav", ""):
                break
    else:
        html = get(base).decode()
        if site == "chemistry":
            html = json.loads(html)["blogPostContentVi"]
    return list(curricula(site, html, base, major, track))


# Identify a faculty by an existing admissions link in its list, never by position.
FACULTY = {"tri tue nhan tao": "cntt", "ky thuat dia chat": "diachat",
           "thiet ke vi mach": "dtvt", "hoa hoc": "hoa", "khoa hoc vat lieu": "vatlieu",
           "khoa hoc moi truong": "moitruong", "sinh hoc": "sinh",
           "cong nghe giao duc": "liennganh", "toan hoc toan ung dung toan tin": "toan",
           "ky thuat hat nhan": "vatly"}


def admissions(html):
    for group in re.findall(r"<ul\b[^>]*>(.*?)</ul>", html, re.S | re.I):
        labels = [s for s, url in Anchors(group, ADMISSIONS).rows
                  if url.startswith("https://tuyensinh.hcmus.edu.vn/")
                  and re.match(r"^(Nhóm ngành|Ngành) ", s, re.I)]
        keys = {FACULTY[n] for s in labels
                if (n := re.sub("^(nhom )?nganh ", "", norm(s.split("(")[0]))) in FACULTY}
        if len(keys) != 1:
            continue
        for s in labels:
            if not s.lower().startswith("ngành ") or "du kien" in norm(s):
                continue
            name = s[6:].split("(")[0].strip()
            if norm(name) == "ky thuat dien tu vien thong":
                name = "Kỹ thuật điện tử – viễn thông"
            track = track_of(norm(s))
            if "(" in s and track == "chuan" and "dai tra" not in norm(s):
                continue
            if re.fullmatch(r"[\w –-]{3,90}", name) and not any(c.isdigit() for c in name):
                yield next(iter(keys)), name[0].upper() + name[1:], track


def dates(text, year, group):
    found = defaultdict(set)
    for line in text.splitlines():
        pair = re.findall(r"\b(\d\d)/(\d\d)/(20\d\d)\b", line)
        if len(pair) != 2:
            continue
        if group == "project":
            label = re.match(rf"^\s*([123])/{year % 100:02}-{(year + 1) % 100:02}\s+1\s+", line)
        else:
            label = re.search(r"\bbat dau (?:hk|hoc ky) *(1|i|2|ii|he|3)\b", norm(line))
        if not label:
            continue
        try:
            start, end = [date(int(y), int(m), int(d)) for d, m, y in pair]
        except ValueError:
            continue
        if start.weekday() != 0 or (end - start).days not in (5, 6):
            continue
        term = {"i": 1, "ii": 2, "he": 3}.get(label[1]) or int(label[1])
        found[term].add(start)
    # Different cohorts can begin HK1 in different weeks. Switch at the first
    # start and retain previous courses during the transition, as in the app.
    if not found[1] or len(found[2]) != 1 or len(found[3]) != 1:
        return None
    if group == "project" and len(found[1]) != 1:
        return None
    starts = [min(found[i]) for i in (1, 2, 3)]
    if all(d.year == year + (i > 0) and d.month in months for i, (d, months) in
           enumerate(zip(starts, [(8, 9, 10), (1, 2, 3), (5, 6, 7, 8)]))):
        return [d.isoformat() for d in starts]


def plan(group):
    if group == "project":
        posts = json.loads(get(CTDA + "posts?categories=1239&per_page=10&_fields=id,title"))
        for post in posts:
            title = norm(post["title"]["rendered"])
            if "ke hoach nam" in title and (m := re.search(r"20\d\d", title)):
                media = json.loads(get(CTDA + f"media?parent={int(post['id'])}&per_page=15&_fields=source_url,title,mime_type"))
                for item in media:
                    url = document(item["source_url"], CTDA)
                    if url and url.startswith(CTDA.split("wp-json")[0]) and "ctda" in url.split("/")[-1].lower():
                        return int(m[0]), url
    else:
        index = get(SCHOOL + "tag/ke-hoach-giang-day/").decode()
        for label, page in Anchors(index, SCHOOL).rows:
            title = norm(label)
            if not page.startswith(SCHOOL) or "dai tra" not in title:
                continue
            if m := re.search(r"ke hoach giang day.*nam hoc (20\d\d)", title):
                for _, link in Anchors(get(page).decode(), page).rows:
                    if url := document(link, SCHOOL):
                        return int(m[1]), url
    raise ValueError("No matching plan")


def calendar(group):
    year, url = plan(group)
    pdf = get(direct_url(url))
    if not pdf.startswith(b"%PDF-"):
        raise ValueError("No PDF")
    def run(args, data):
        return subprocess.check_output(args, input=data, timeout=60)
    text = run(["pdftotext", "-layout", "-", "-"], pdf).decode()
    starts = dates(text, year, group)
    if not starts and group == "standard":
        # The school often publishes a scanned table with an inaccurate text layer.
        pages = []
        for page in range(1, min(text.count("\f"), 6) + 1):
            image = run(["pdftoppm", "-f", str(page), "-singlefile", "-gray", "-scale-to", "2400", "-"], pdf)
            pages.append(run(["tesseract", "stdin", "stdout", "--tessdata-dir",
                              str(ROOT / "apps/desktop/assets"), "-l", "vie", "--psm", "6"], image).decode())
        starts = dates("\n".join(pages), year, group)
    if not starts:
        raise ValueError(f"Cannot verify three starts for {year}")
    return [group, year, starts, url]


def merge(old, results):
    links = {tuple(row[:3]): row[3] for row in old["curricula"]}
    candidates = defaultdict(set)
    for name, track, year, url in results:
        candidates[name, track, year].add(url)
    for key, urls in candidates.items():
        if len(urls) == 1:
            links[key] = next(iter(urls))
        else:
            print("Ambiguous curriculum, keeping previous entry", key)
    old["curricula"] = [[*k, v] for k, v in sorted(links.items())]


def main():
    data = json.loads(OUTPUT.read_text()) if OUTPUT.exists() else {
        "version": 1, "majors": [], "curricula": [], "terms": [], "sources": {}}
    jobs = {s[0]: (scan, s) for s in sources()}
    jobs["admissions"] = (lambda url: list(admissions(get(url).decode())), ADMISSIONS)
    for group in ("project", "standard"):
        jobs[group] = (calendar, group)
    terms = {tuple(row[:2]): row for row in data["terms"]}
    majors = set(map(tuple, data["majors"]))
    rows = []
    with ThreadPoolExecutor(5) as pool:
        pending = {key: pool.submit(fn, arg) for key, (fn, arg) in jobs.items()}
        for key, task in pending.items():
            try:
                result = task.result()
                if not result:
                    raise ValueError("No matching records")
                if key == "admissions":
                    majors.update(result)
                elif key in ("project", "standard"):
                    terms[tuple(result[:2])] = result
                else:
                    rows.extend(result)
            except (ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
                print(f"::warning::Keeping previous records for {key} ({str(error)[:110]})")
    if not rows:
        raise SystemExit("No faculty records found")
    known = {tuple(r) for r in data["curricula"]}
    checks = sorted({row[3] for row in rows if row not in known})
    with ThreadPoolExecutor(4) as pool:
        verified = {url for url, ok in zip(checks, pool.map(pdf_header, checks)) if ok}
    print(f"Verified {len(verified)} of {len(checks)} new documents")
    merge(data, [row for row in rows if row in known or row[3] in verified])
    data["terms"] = sorted(terms.values())
    data["majors"] = sorted(majors)
    for name in ("curricula", "majors", "terms"):
        print(name, len(data[name]))
        if not data[name]:
            raise SystemExit("Missing required records")
    # One record per line keeps automated commits easy to review.
    fields = []
    for key, value in data.items():
        encoded = json.dumps(value, ensure_ascii=False)
        if isinstance(value, list):
            encoded = "[\n    " + ",\n    ".join(json.dumps(v, ensure_ascii=False) for v in value) + "\n  ]"
        fields.append(f'  "{key}": {encoded}')
    output = "{\n" + ",\n".join(fields) + "\n}\n"
    if len(output.encode()) > 512 * 1024:
        raise SystemExit("Catalog exceeds app limit")
    OUTPUT.write_text(output)


if __name__ == "__main__":
    main()
