"""Exercise the installed helpers over binary pipes, without tools from PATH."""
import os
import subprocess
import sys
from pathlib import Path

tools = Path(sys.argv[1]).resolve() / "pdf-tools"
model = Path(__file__).resolve().parents[1] / "assets"
env = dict(os.environ, OMP_THREAD_LIMIT="1")
if os.name == "nt":
    env["PATH"] = str(Path(os.environ["SystemRoot"]) / "System32")


def run(name, args, data):
    command = [tools / (name + ".exe"), *args]
    if os.name != "nt":
        command.insert(0, "wine")
    return subprocess.run(command, input=data, stdout=subprocess.PIPE,
                          check=True, timeout=45, env=env).stdout


# Build one real PDF page with a text layer and a known date.
stream = b"BT /F1 44 Tf 45 90 Td (25/12/2026) Tj ET\n"
font = (model / "LumusSans-Regular.ttf").read_bytes()
objects = [
    b"<< /Type /Catalog /Pages 2 0 R >>",
    b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 350 210] "
    b"/Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>",
    b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"endstream",
    b"<< /Type /Font /Subtype /TrueType /BaseFont /LumusSans-Regular /Encoding /WinAnsiEncoding "
    b"/FontDescriptor 6 0 R /FirstChar 47 /LastChar 57 /Widths [400 630 500 620 620 640 620 620 590 630 620] >>",
    b"<< /Type /FontDescriptor /FontName /LumusSans-Regular /Flags 32 /FontBBox [-100 -250 1100 1000] "
    b"/Ascent 950 /Descent -250 /CapHeight 700 /ItalicAngle 0 /StemV 80 /FontFile2 7 0 R >>",
    b"<< /Length %d /Length1 %d >>\nstream\n" % (len(font), len(font)) + font + b"\nendstream",
]
pdf = b"%PDF-1.4\n"
xref = b"xref\n0 8\n0000000000 65535 f \n"
for number, obj in enumerate(objects, 1):
    xref += b"%010d 00000 n \n" % len(pdf)
    pdf += b"%d 0 obj\n" % number + obj + b"\nendobj\n"
pdf += xref + b"trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % len(pdf)
text = run("pdftotext", ["-layout", "-enc", "UTF-8", "-", "-"], pdf)
image = run("pdftoppm", ["-singlefile", "-gray", "-scale-to", "1400", "-f", "1", "-"], pdf)
if os.name != "nt":
    model = subprocess.check_output(["winepath", "-w", model], text=True).strip()
ocr = run("tesseract", ["stdin", "stdout", "--tessdata-dir", model, "-l", "vie"], image)
if b"25/12/2026" not in text or b"25/12/2026" not in ocr:
    raise SystemExit(f"Unexpected PDF text {text!r} or OCR {ocr!r}")
print("Windows PDF text, rendering and Vietnamese OCR passed.")
