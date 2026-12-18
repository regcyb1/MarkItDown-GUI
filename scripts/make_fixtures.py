# /// script
# requires-python = ">=3.10"
# dependencies = ["python-docx", "python-pptx", "openpyxl", "xlwt", "reportlab", "pillow"]
# ///
"""Regenerate synthetic fixtures. Run: uv run scripts/make_fixtures.py
All content is invented. Never put real people or records here."""
import json
from pathlib import Path

from docx import Document
from openpyxl import Workbook
from pptx import Presentation
from pptx.util import Inches
from reportlab.lib.pagesizes import A4
from reportlab.pdfgen import canvas
import xlwt

OUT = Path(__file__).resolve().parent.parent / "fixtures"


def docx():
    d = Document()
    d.add_heading("Garden Club Handbook", level=1)
    d.add_paragraph("Welcome to the fictional Garden Club. This text is synthetic.")
    d.add_heading("Weekly Tasks", level=2)
    for t in ["Water the tomatoes", "Turn the compost", "Label new seedlings"]:
        d.add_paragraph(t, style="List Bullet")
    d.add_heading("Plot Sizes", level=2)
    tbl = d.add_table(rows=3, cols=2)
    for r, (a, b) in enumerate([("Plot", "Square metres"), ("North", "12"), ("South", "9")]):
        tbl.cell(r, 0).text, tbl.cell(r, 1).text = a, b
    d.save(OUT / "docx" / "sample.docx")


def pptx():
    p = Presentation()
    s = p.slides.add_slide(p.slide_layouts[1])
    s.shapes.title.text = "Solar System Basics"
    s.placeholders[1].text = "Eight planets\nOne star"
    s.notes_slide.notes_text_frame.text = "Speaker note: mention Pluto politely."
    s2 = p.slides.add_slide(p.slide_layouts[5])
    s2.shapes.title.text = "Planet Table"
    t = s2.shapes.add_table(3, 2, Inches(1), Inches(2), Inches(6), Inches(1.5)).table
    for r, (a, b) in enumerate([("Planet", "Moons"), ("Earth", "1"), ("Mars", "2")]):
        t.cell(r, 0).text, t.cell(r, 1).text = a, b
    p.save(OUT / "pptx" / "sample.pptx")


ROWS = [("Fruit", "Price", "Stock"), ("Apple", 1.2, 40), ("Banana", 0.5, 120), ("Cherry", 3.0, 15)]


def xlsx():
    wb = Workbook()
    ws = wb.active
    ws.title = "Inventory"
    for row in ROWS:
        ws.append(row)
    ws2 = wb.create_sheet("Schedule")
    ws2.append(["Week 1", None, "Week 2"])
    ws2.merge_cells("A1:B1")  # merged header cell
    ws2.append(["Mon", "Tue", "Mon"])
    ws2.append(["Dig", "Plant", "Water"])
    wb.save(OUT / "xlsx" / "sample.xlsx")


def xls():
    wb = xlwt.Workbook()
    ws = wb.add_sheet("Inventory")
    for r, row in enumerate(ROWS):
        for c, v in enumerate(row):
            ws.write(r, c, v)
    wb.save(str(OUT / "xls" / "sample.xls"))


def text_formats():
    (OUT / "csv" / "sample.csv").write_text("\n".join(",".join(map(str, r)) for r in ROWS) + "\n")
    (OUT / "json" / "sample.json").write_text(json.dumps({"club": "Chess", "members": ["Ada", "Alan"], "founded": 1999}, indent=2) + "\n")
    (OUT / "html" / "sample.html").write_text(
        "<!DOCTYPE html><html><head><title>Recipe</title></head><body>"
        "<h1>Pancakes</h1><p>A <a href=\"https://example.com\">simple</a> recipe.</p>"
        "<ul><li>Flour</li><li>Milk</li><li>Eggs</li></ul>"
        "<table><tr><th>Step</th><th>Minutes</th></tr><tr><td>Mix</td><td>5</td></tr></table>"
        "</body></html>\n")
    (OUT / "txt" / "sample.txt").write_text("Plain notes.\nSecond line.\n")


def pdf():
    c = canvas.Canvas(str(OUT / "pdf" / "sample.pdf"), pagesize=A4)
    c.setFont("Helvetica-Bold", 18)
    c.drawString(72, 770, "Bicycle Maintenance")
    c.setFont("Helvetica", 12)
    c.drawString(72, 740, "Check tyre pressure every week. This document is synthetic.")
    c.save()


def pdf_rich():
    from reportlab.lib.styles import getSampleStyleSheet
    from reportlab.platypus import (ListFlowable, ListItem, PageBreak, Paragraph,
                                    SimpleDocTemplate, Table)
    ss = getSampleStyleSheet()
    story = [
        Paragraph("Community Garden Report", ss["Title"]),
        Paragraph("Summary", ss["Heading1"]),
        Paragraph("This synthetic report describes a fictional garden. It has enough text that "
                  "line wrapping occurs naturally across the page width.", ss["Normal"]),
        Paragraph("Tasks", ss["Heading2"]),
        ListFlowable([ListItem(Paragraph(t, ss["Normal"])) for t in
                      ["Water beds", "Fix fence", "Order seeds"]], bulletType="bullet"),
        Paragraph("Budget", ss["Heading2"]),
        Table([["Item", "Cost"], ["Soil", "40"], ["Seeds", "15"]]),
        PageBreak(),
        Paragraph("Page Two", ss["Heading1"]),
        Paragraph("Second page text with numbers 12, 3.5 and symbols & < >.", ss["Normal"]),
    ]
    SimpleDocTemplate(str(OUT / "pdf" / "report.pdf"), pagesize=A4).build(story)


def images():
    from PIL import Image
    img = Image.new("RGB", (64, 48), (40, 120, 200))
    exif = Image.Exif()
    exif[0x010E] = "A blue test square"         # ImageDescription
    exif[0x013B] = "DocDrop Fixtures"           # Artist
    exif.get_ifd(0x8769)[0x9003] = "2024:05:06 07:08:09"  # DateTimeOriginal
    exif.get_ifd(0x8769)[0x9004] = "2024:05:06 07:08:09"  # CreateDate
    gps = exif.get_ifd(0x8825)                   # GPS: a made-up point
    gps[1], gps[2] = "N", (51.0, 30.0, 12.5)
    gps[3], gps[4] = "W", (0.0, 7.0, 39.0)
    img.save(OUT / "jpg" / "sample.jpg", exif=exif, quality=90)
    Image.new("RGBA", (32, 16), (0, 0, 0, 0)).save(OUT / "png" / "sample.png")


def scans():
    """Text rendered as pictures, for OCR tests."""
    from PIL import Image, ImageDraw, ImageFont
    from reportlab.pdfgen import canvas
    font = ImageFont.load_default(size=36)
    img = Image.new("RGB", (1000, 300), "white")
    d = ImageDraw.Draw(img)
    for y, line in [(40, "Scanned Notice"), (120, "The library opens at nine."),
                    (200, "Bring your own pencil.")]:
        d.text((40, y), line, fill="black", font=font)
    img.save(OUT / "png" / "scan.png")
    c = canvas.Canvas(str(OUT / "pdf" / "scanned.pdf"), pagesize=A4)  # image only
    c.drawImage(str(OUT / "png" / "scan.png"), 50, 500, width=500, height=150)
    c.save()
    c = canvas.Canvas(str(OUT / "pdf" / "scanned2.pdf"), pagesize=A4)  # two image-only pages
    for _ in range(2):
        c.drawImage(str(OUT / "png" / "scan.png"), 50, 500, width=500, height=150)
        c.showPage()
    c.save()
    c = canvas.Canvas(str(OUT / "pdf" / "mixed.pdf"), pagesize=A4)    # text + image
    c.setFont("Helvetica", 14)
    c.drawString(72, 780, "Real text heading line")
    c.drawImage(str(OUT / "png" / "scan.png"), 50, 500, width=500, height=150)
    c.save()
    d = Document()
    d.add_heading("Poster Notes", level=1)
    d.add_paragraph("The poster below is a picture.")
    d.add_picture(str(OUT / "png" / "scan.png"))
    d.save(OUT / "docx" / "poster.docx")


if __name__ == "__main__":
    for d in ["docx", "pptx", "xlsx", "xls", "csv", "json", "html", "txt", "pdf", "jpg", "png"]:
        (OUT / d).mkdir(parents=True, exist_ok=True)
    docx(); pptx(); xlsx(); xls(); text_formats(); pdf(); pdf_rich(); images(); scans()
    print("fixtures written to", OUT)
